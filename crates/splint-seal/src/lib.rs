//! Seal an exported demo so a copy (the one on the customer laptop) can be checked file by file.
//!
//! The tree, its domain separation and the inclusion proofs come from ruvnet/RuCelium's
//! `rucelium-notary`. A seal is not a signature: whoever can rewrite both the receipt and the
//! ZIP can make them agree, so the presenter compares the short code from their own export.
use rucelium_notary::{hex_decode32, hex_encode, leaf_hash, verify_inclusion};
use rucelium_notary::{InclusionProof, MerkleTree};
use serde::{Deserialize, Serialize};
use splint_types::{Bundle, BundlePath};
use std::collections::BTreeSet;

pub const ALGORITHM: &str = "rucelium-notary/merkle-sha256@1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SealedFile {
    pub path: String,
    pub proof: InclusionProof,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Seal {
    pub algorithm: String,
    pub root: String,
    pub files: Vec<SealedFile>,
}

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum SealError {
    #[error("this is not a Demo Splint receipt with a seal")]
    NoSeal,
    #[error("the seal in this receipt is inconsistent: {0}")]
    Damaged(&'static str),
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Check {
    /// First twelve characters of the root, short enough to read aloud.
    pub code: String,
    pub matching: usize,
    pub changed: Vec<String>,
    pub missing: Vec<String>,
    pub added: Vec<String>,
}

impl Check {
    pub fn intact(&self) -> bool {
        self.changed.is_empty() && self.missing.is_empty() && self.added.is_empty()
    }
}

/// The path is part of the leaf, so content cannot move to another name unnoticed.
fn leaf(path: &str, bytes: &[u8]) -> [u8; 32] {
    let mut data = Vec::with_capacity(path.len() + bytes.len() + 8);
    data.extend_from_slice(&(path.len() as u64).to_le_bytes());
    data.extend_from_slice(path.as_bytes());
    data.extend_from_slice(bytes);
    leaf_hash(&data)
}

pub fn code(root: &str) -> String {
    root.chars().take(12).collect()
}

pub fn seal(bundle: &Bundle) -> Seal {
    let tree = MerkleTree::build(
        bundle
            .files
            .iter()
            .map(|(p, b)| leaf(p.as_str(), b))
            .collect(),
    );
    let files = bundle
        .files
        .keys()
        .enumerate()
        .filter_map(|(i, p)| {
            tree.prove(i).map(|proof| SealedFile {
                path: p.as_str().to_owned(),
                proof,
            })
        })
        .collect();
    Seal {
        algorithm: ALGORITHM.into(),
        root: hex_encode(&tree.root()),
        files,
    }
}

/// Read the `seal` member of a receipt.
pub fn from_receipt(json: &str) -> Result<Seal, SealError> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| SealError::NoSeal)?;
    let seal = value.get("seal").cloned().ok_or(SealError::NoSeal)?;
    serde_json::from_value(seal).map_err(|_| SealError::NoSeal)
}

pub fn check(copy: &Bundle, seal: &Seal) -> Result<Check, SealError> {
    if seal.algorithm != ALGORITHM {
        return Err(SealError::Damaged("unknown algorithm"));
    }
    let root = hex_decode32(&seal.root).ok_or(SealError::Damaged("root is not a digest"))?;
    let mut listed = BTreeSet::new();
    let count = seal.files.len();
    let mut out = Check {
        code: code(&seal.root),
        ..Check::default()
    };
    for (i, file) in seal.files.iter().enumerate() {
        // Every position must appear once, or a receipt could omit a file and still "match".
        if file.proof.leaf_index != i || file.proof.leaf_count != count {
            return Err(SealError::Damaged("the file list is incomplete"));
        }
        let path = BundlePath::new(&file.path).map_err(|_| SealError::Damaged("unsafe path"))?;
        if !listed.insert(path.clone()) {
            return Err(SealError::Damaged("a file is listed twice"));
        }
        match copy.files.get(&path) {
            None => out.missing.push(file.path.clone()),
            Some(bytes) if verify_inclusion(&leaf(&file.path, bytes), &file.proof, &root) => {
                out.matching += 1;
            }
            Some(_) => out.changed.push(file.path.clone()),
        }
    }
    out.added = copy
        .files
        .keys()
        .filter(|p| !listed.contains(p))
        .map(|p| p.as_str().to_owned())
        .collect();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(files: &[(&str, &str)]) -> Bundle {
        let mut b = Bundle::default();
        for (n, body) in files {
            b.files
                .insert(BundlePath::new(n).unwrap(), body.as_bytes().to_vec());
        }
        b
    }
    const FILES: &[(&str, &str)] = &[("a.html", "1"), ("b.js", "2"), ("c.css", "3")];

    #[test]
    fn an_identical_copy_matches_through_a_receipt() {
        let original = bundle(FILES);
        let json = serde_json::json!({ "seal": seal(&original) }).to_string();
        let report = check(&original, &from_receipt(&json).unwrap()).unwrap();
        assert!(report.intact());
        assert_eq!((report.matching, report.code.len()), (3, 12));
    }

    #[test]
    fn names_the_changed_missing_and_added_files() {
        let sealed = seal(&bundle(FILES));
        let copy = bundle(&[("a.html", "1"), ("b.js", "2 "), ("d.png", "3")]);
        let report = check(&copy, &sealed).unwrap();
        assert_eq!(report.changed, ["b.js"]);
        assert_eq!(report.missing, ["c.css"]);
        assert_eq!(report.added, ["d.png"]);
        assert!(!report.intact());
    }

    #[test]
    fn a_trimmed_or_edited_receipt_is_refused() {
        let good = seal(&bundle(FILES));
        let mut trimmed = good.clone();
        trimmed.files.pop();
        assert!(matches!(
            check(&bundle(FILES), &trimmed),
            Err(SealError::Damaged(_))
        ));
        let mut renamed = good.clone();
        renamed.files[0].path = "z.html".into();
        assert!(!check(&bundle(FILES), &renamed).unwrap().intact());
        assert_eq!(from_receipt("{}"), Err(SealError::NoSeal));
        let mut other = good;
        other.algorithm = "md5".into();
        assert!(check(&bundle(FILES), &other).is_err());
    }
}
