//! Receipt binding the input, the decisions and the output. It records what was checked,
//! and it is not a signature.
use serde::Serialize;
use splint_types::sha256_hex;
use splint_verify::StepResult;

#[derive(Debug, Serialize)]
pub struct Receipt<'a> {
    pub schema: &'static str,
    pub source_sha256: &'a str,
    pub repaired_sha256: &'a str,
    pub journey_origin: &'a str,
    pub steps: &'a [StepResult],
    pub changed_files: Vec<String>,
    /// Dependencies deleted rather than restored. A step can load and still lack these features.
    pub removed_dependencies: Vec<String>,
    pub method: &'static str,
    pub not_checked: &'static [&'static str],
}

pub const NOT_CHECKED: &[&str] = &[
    "URLs assembled at run time",
    "caption tracks, which browsers do not load from a folder",
    "relative imports between ES modules in the preview",
    "application behaviour, layout and server-side APIs",
];

pub fn render(receipt: &Receipt<'_>) -> Result<(String, String), String> {
    let json = serde_json::to_string_pretty(receipt).map_err(|e| e.to_string())?;
    let digest = sha256_hex(json.as_bytes());
    Ok((json, digest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn states_what_was_removed_and_not_checked_with_a_digest_of_itself() {
        let r = Receipt {
            schema: "demo-splint/receipt@1",
            source_sha256: "aa",
            repaired_sha256: "bb",
            journey_origin: "authored",
            steps: &[],
            changed_files: vec!["index.html".into()],
            removed_dependencies: vec!["index.html|x.js".into()],
            method: "static",
            not_checked: NOT_CHECKED,
        };
        let (json, digest) = render(&r).unwrap();
        assert!(json.contains("index.html|x.js") && json.contains("run time"));
        assert_eq!(digest, sha256_hex(json.as_bytes()));
    }
}
