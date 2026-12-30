//! Find values that must not leave with an exported demo. This crate cuts text into candidate
//! values and keeps the review state; whether a value looks like a secret is decided by
//! ruvnet/metaharness's `looksLikeSecretValue`, outside this crate. Without its verdicts the
//! review stays unjudged and export is refused.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use splint_types::Bundle;
use std::collections::BTreeSet;

/// The shortest value the judge considers.
const MIN: usize = 20;
const MAX_CANDIDATES: usize = 200_000;
pub const MASK: &str = "REDACTED-BY-DEMO-SPLINT";

#[derive(Debug, Clone, PartialEq)]
struct Candidate {
    file: String,
    line: usize,
    value: String,
    /// Found inside data built into the file, so it cannot be masked in place.
    embedded: bool,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Hit {
    /// Position used to keep this one value while masking the others.
    pub id: usize,
    /// The user wants this value shipped unchanged.
    pub kept: bool,
    pub file: String,
    pub line: usize,
    /// Only the first characters; the report must not repeat the secret.
    pub preview: String,
    pub embedded: bool,
}

#[derive(Debug, Default)]
pub struct Review {
    candidates: Vec<Candidate>,
    verdicts: Option<Vec<bool>>,
    mask: Option<bool>,
    kept: BTreeSet<usize>,
    /// Too many values to check all of them.
    overflow: bool,
    unread: Vec<String>,
}

/// Split `line` into its plain text and the base64 payloads of any `data:` URLs.
fn payloads(line: &str) -> (String, Vec<&str>) {
    let (mut plain, mut encoded, mut rest) = (String::new(), Vec::new(), line);
    while let Some(at) = rest.find("base64,") {
        let start = at + "base64,".len();
        let length = rest[start..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || "+/=".contains(c)))
            .unwrap_or(rest.len() - start);
        plain.push_str(&rest[..at]);
        plain.push(' ');
        encoded.push(&rest[start..start + length]);
        rest = &rest[start + length..];
    }
    plain.push_str(rest);
    (plain, encoded)
}

fn cut(file: &str, text: &str, embedded: bool, out: &mut Vec<Candidate>) {
    for (n, line) in text.lines().enumerate() {
        let (plain, encoded) = payloads(line);
        // Data built into the file is judged by its content, not by its encoding.
        for payload in encoded {
            if let Some(decoded) = STANDARD
                .decode(payload)
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .filter(|_| !embedded)
            {
                cut(file, &decoded, true, out);
            }
        }
        let splits = |c: char| {
            c.is_whitespace()
                || c == char::REPLACEMENT_CHARACTER
                || "\"'`<>(){}[],;=:?&|\\".contains(c)
        };
        let values: Vec<&str> = if plain.contains("PRIVATE KEY-----") {
            vec![plain.trim()]
        } else {
            plain.split(splits).filter(|p| p.len() >= MIN).collect()
        };
        for value in values {
            // Integrity digests are public by construction.
            if !["sha256-", "sha384-", "sha512-"]
                .iter()
                .any(|p| value.starts_with(p))
            {
                out.push(Candidate {
                    file: file.to_owned(),
                    line: n + 1,
                    value: value.to_owned(),
                    embedded,
                });
            }
        }
    }
}

/// A reference to a file this demo ships is its own name, not a secret.
fn names_a_file(value: &str, bundle: &Bundle) -> bool {
    let mut path = value;
    while let Some(rest) = ["./", "../", "/"].iter().find_map(|p| path.strip_prefix(p)) {
        path = rest;
    }
    !path.contains("://")
        && bundle.files.keys().any(|k| {
            k.as_str() == path
                || k.as_str()
                    .strip_suffix(path)
                    .is_some_and(|head| head.ends_with('/'))
        })
}

/// Every file is read as text unless it holds a zero byte, whatever its name says.
/// Returns the candidates, whether the limit was passed, and the files not read.
fn candidates(bundle: &Bundle) -> (Vec<Candidate>, bool, Vec<String>) {
    let (mut out, mut unread, mut overflow) = (Vec::new(), Vec::new(), false);
    let mut seen = BTreeSet::new();
    for (path, bytes) in &bundle.files {
        if bytes.contains(&0) {
            unread.push(path.as_str().to_owned());
            continue;
        }
        let mut found = Vec::new();
        cut(
            path.as_str(),
            &String::from_utf8_lossy(bytes),
            false,
            &mut found,
        );
        for c in found
            .into_iter()
            .filter(|c| !names_a_file(&c.value, bundle))
        {
            // A value repeated in one file is one decision.
            if seen.insert((c.file.clone(), c.value.clone())) {
                if out.len() < MAX_CANDIDATES {
                    out.push(c);
                } else {
                    overflow = true;
                }
            }
        }
    }
    (out, overflow, unread)
}

/// Replace each value in the text and inside any data built into it.
fn masked(text: &str, values: &[&str]) -> String {
    let mut out = text.to_owned();
    for payload in payloads_of(text) {
        let Some(decoded) = STANDARD
            .decode(payload)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
        else {
            continue;
        };
        let clean = values
            .iter()
            .fold(decoded.clone(), |t, v| t.replace(v, MASK));
        if clean != decoded {
            out = out.replace(payload, &STANDARD.encode(clean));
        }
    }
    values.iter().fold(out, |t, v| t.replace(v, MASK))
}

/// Replace bytes without assuming the file is valid UTF-8.
fn masked_bytes(bytes: &[u8], values: &[&str]) -> Vec<u8> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return masked(text, values).into_bytes();
    }
    values.iter().fold(bytes.to_vec(), |data, v| {
        let (mut out, mut i) = (Vec::with_capacity(data.len()), 0);
        while i < data.len() {
            if data[i..].starts_with(v.as_bytes()) {
                out.extend_from_slice(MASK.as_bytes());
                i += v.len();
            } else {
                out.push(data[i]);
                i += 1;
            }
        }
        out
    })
}

fn payloads_of(text: &str) -> Vec<&str> {
    text.lines().flat_map(|l| payloads(l).1).collect()
}

impl Review {
    /// Look at a new copy. Earlier verdicts and choices survive only if nothing changed.
    pub fn update(&mut self, bundle: &Bundle) {
        let (next, overflow, unread) = candidates(bundle);
        self.overflow = overflow;
        self.unread = unread;
        if next != self.candidates {
            self.candidates = next;
            self.verdicts = None;
            self.mask = None;
            self.kept.clear();
        }
    }

    /// Binary files, which are not checked.
    pub fn unread(&self) -> &[String] {
        &self.unread
    }

    /// Keep one value out of the masking.
    pub fn keep(&mut self, id: usize, keep: bool) {
        if keep {
            self.kept.insert(id);
        } else {
            self.kept.remove(&id);
        }
    }

    /// The values to be judged, in order.
    pub fn values(&self) -> Vec<&str> {
        self.candidates.iter().map(|c| c.value.as_str()).collect()
    }

    pub fn judge(&mut self, verdicts: Vec<bool>) -> Result<(), String> {
        if verdicts.len() != self.candidates.len() {
            return Err("the secret check answered for a different copy".into());
        }
        self.verdicts = Some(verdicts);
        Ok(())
    }

    pub fn judged(&self) -> bool {
        self.verdicts.is_some()
    }

    fn flagged(&self) -> impl Iterator<Item = (usize, &Candidate)> {
        self.candidates
            .iter()
            .zip(self.verdicts.iter().flatten())
            .enumerate()
            .filter(|(_, (_, v))| **v)
            .map(|(id, (c, _))| (id, c))
    }

    pub fn hits(&self) -> Vec<Hit> {
        self.flagged()
            .map(|(id, c)| Hit {
                id,
                kept: self.kept.contains(&id),
                file: c.file.clone(),
                line: c.line,
                preview: format!("{}…", c.value.chars().take(6).collect::<String>()),
                embedded: c.embedded,
            })
            .collect()
    }

    pub fn masking(&self) -> Option<bool> {
        self.mask
    }

    pub fn choose(&mut self, mask: bool) {
        self.mask = Some(mask);
    }

    /// The copy to export: refused until judged, and until the user decides about any hit.
    pub fn release(&self, bundle: &Bundle) -> Result<Bundle, String> {
        if self.overflow {
            return Err("there are too many values to check them all".into());
        }
        if !self.judged() || candidates(bundle).0 != self.candidates {
            return Err("the secret check has not run on this copy".into());
        }
        if self.flagged().next().is_none() {
            return Ok(bundle.clone());
        }
        let Some(mask) = self.mask else {
            return Err("decide about the values that look like secrets first".into());
        };
        let mut out = bundle.clone();
        if !mask {
            return Ok(out);
        }
        for (path, bytes) in &mut out.files {
            let mut values: Vec<&str> = self
                .flagged()
                .filter(|(id, _)| !self.kept.contains(id))
                .map(|(_, c)| c)
                .filter(|c| c.file == path.as_str())
                .map(|c| c.value.as_str())
                .collect();
            // Longest first, so one value inside another is not left half visible.
            values.sort_by_key(|v| std::cmp::Reverse(v.len()));
            if !values.is_empty() {
                *bytes = masked_bytes(bytes, &values);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splint_types::BundlePath;

    fn bundle(body: &str) -> Bundle {
        let mut b = Bundle::default();
        b.files
            .insert(BundlePath::new("app.js").unwrap(), body.as_bytes().to_vec());
        b
    }
    // Stand-in judge for this crate's own rules; the real one is exercised by web tests.
    fn judge(r: &mut Review) {
        let v = r.values().iter().map(|v| v.starts_with("tok_")).collect();
        r.judge(v).unwrap();
    }
    fn token() -> String {
        format!("tok_{}", "a1B2".repeat(8))
    }

    #[test]
    fn export_is_refused_until_judged_and_decided_then_masked() {
        let b = bundle(&format!("const k = '{}';", token()));
        let mut r = Review::default();
        r.update(&b);
        assert!(r.release(&b).unwrap_err().contains("not run"));
        judge(&mut r);
        assert!(r.release(&b).unwrap_err().contains("decide"));
        assert_eq!(r.hits()[0].preview, "tok_a1…");
        r.choose(true);
        let out = r.release(&b).unwrap();
        let text = out.text(&BundlePath::new("app.js").unwrap()).unwrap();
        assert_eq!(text, format!("const k = '{MASK}';"));
        r.choose(false);
        assert_eq!(r.release(&b).unwrap(), b);
    }

    #[test]
    fn reads_any_text_file_and_skips_only_binaries_and_public_values() {
        let mut b = Bundle::default();
        let mut put = |n: &str, v: Vec<u8>| b.files.insert(BundlePath::new(n).unwrap(), v);
        put(".env.local", token().into_bytes());
        put("a.js", [token().as_bytes(), &[0xE9]].concat());
        put("x.bin", vec![0, 1]);
        put(
            "i.html",
            b"sha384-AbCd0123456789AbCd0123456789 ../assets/Images2024/HeroBannerLarge.png"
                .to_vec(),
        );
        put("assets/Images2024/HeroBannerLarge.png", vec![0]);
        let mut r = Review::default();
        r.update(&b);
        assert_eq!(r.values().len(), 2, "{:?}", r.values());
        assert_eq!(
            r.unread(),
            ["assets/Images2024/HeroBannerLarge.png", "x.bin"]
        );
        judge(&mut r);
        r.choose(true);
        r.keep(r.hits()[0].id, true);
        let out = r.release(&b).unwrap();
        assert_eq!(
            out.files[&BundlePath::new(".env.local").unwrap()],
            token().into_bytes()
        );
        assert_eq!(
            out.files[&BundlePath::new("a.js").unwrap()],
            [MASK.as_bytes(), &[0xE9]].concat()
        );
    }

    #[test]
    fn looks_inside_embedded_data_and_forgets_verdicts_on_change() {
        let inner = STANDARD.encode(format!("{{\"k\":\"{}\"}}", token()));
        let b = bundle(&format!("fetch('data:application/json;base64,{inner}')"));
        let mut r = Review::default();
        r.update(&b);
        judge(&mut r);
        assert!(r.hits().iter().any(|h| h.embedded));
        r.choose(true);
        let mut again = Review::default();
        again.update(&r.release(&b).unwrap());
        judge(&mut again);
        assert!(again.hits().is_empty(), "masked inside the data URL too");
        r.update(&bundle("const clean = 1;"));
        assert!(!r.judged());
        assert!(r.judge(vec![true; 9]).is_err());
    }
}
