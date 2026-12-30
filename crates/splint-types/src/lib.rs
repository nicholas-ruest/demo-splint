//! Shared ubiquitous language: a bundle of files and the references between them.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// A normalized, bundle-relative POSIX path. Invariant: no empty, `.` or `..` segment.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BundlePath(String);

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum PathError {
    #[error("path is empty")]
    Empty,
    #[error("path escapes the bundle or is absolute: {0}")]
    Unsafe(String),
}

impl BundlePath {
    pub fn new(raw: &str) -> Result<Self, PathError> {
        if raw.is_empty() {
            return Err(PathError::Empty);
        }
        let bad = raw.len() > 512
            || raw.contains(['\\', '\0', ':'])
            || raw
                .split('/')
                .any(|s| s.is_empty() || s == "." || s == "..");
        if bad {
            return Err(PathError::Unsafe(raw.to_owned()));
        }
        Ok(Self(raw.to_owned()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn file_name(&self) -> &str {
        self.0.rsplit('/').next().unwrap_or(&self.0)
    }
    pub fn extension(&self) -> String {
        self.file_name()
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default()
    }
}

/// Files of one demo, ordered so every derived artifact is deterministic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bundle {
    pub files: BTreeMap<BundlePath, Vec<u8>>,
}

impl Bundle {
    pub fn text(&self, path: &BundlePath) -> Option<&str> {
        self.files
            .get(path)
            .and_then(|b| std::str::from_utf8(b).ok())
    }
    /// Length-prefixed digest so file boundaries cannot be confused.
    pub fn digest(&self) -> String {
        let mut h = Sha256::new();
        for (p, b) in &self.files {
            h.update((p.as_str().len() as u64).to_le_bytes());
            h.update(p.as_str());
            h.update((b.len() as u64).to_le_bytes());
            h.update(b);
        }
        hex(&h.finalize())
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What a reference does for the page that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefKind {
    Script,
    Style,
    Image,
    Font,
    Media,
    Data,
    /// ES modules and workers: browsers refuse them for pages opened from a folder.
    Module,
    /// `<script type=module src>`: the one module form that can become a classic script.
    ModuleScript,
    Navigation,
    Hint,
}

/// A reference as written in a source file, before resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawRef {
    pub raw: String,
    pub kind: RefKind,
    /// References sharing a group are alternatives: any one satisfies the page.
    pub group: Option<u32>,
    /// Carries `crossorigin` or `integrity`, which browsers enforce and a folder cannot satisfy.
    pub cors: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_traversal_and_absolute() {
        for bad in ["", "../a", "/a", "a//b", "a/./b", "c:\\x", "a\\b"] {
            assert!(BundlePath::new(bad).is_err(), "{bad}");
        }
        assert_eq!(BundlePath::new("a/b.PNG").unwrap().extension(), "png");
    }
    #[test]
    fn digest_respects_file_boundaries() {
        let mk = |n: &str, b: &[u8]| {
            let mut x = Bundle::default();
            x.files.insert(BundlePath::new(n).unwrap(), b.to_vec());
            x.digest()
        };
        assert_ne!(mk("ab", b"c"), mk("a", b"bc"));
    }
}
