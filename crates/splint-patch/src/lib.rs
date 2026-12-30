//! Apply accepted repairs to a copy. Invariant: the source bundle is never mutated.
use base64::{engine::general_purpose::STANDARD, Engine};
use splint_candidates::{Fix, Proposal};
use splint_types::{Bundle, BundlePath};
use std::collections::BTreeMap;

pub type Changes = BTreeMap<BundlePath, BTreeMap<String, Option<String>>>;

/// Human choices override automatic repairs; `Keep` changes nothing.
pub fn changes(
    source: &Bundle,
    proposals: &[Proposal],
    choices: &BTreeMap<String, Fix>,
) -> Changes {
    let mut out = Changes::new();
    for p in proposals {
        let new = match choices.get(&p.finding.id).or(p.automatic.as_ref()) {
            Some(Fix::Point { target }) => Some(target.clone()),
            Some(Fix::Embed { file }) => match embed(source, file) {
                Some(url) => Some(url),
                None => continue,
            },
            Some(Fix::Remove) => None,
            Some(Fix::Keep) | None => continue,
        };
        out.entry(p.finding.file.clone())
            .or_default()
            .insert(p.finding.raw.clone(), new);
    }
    out
}

fn embed(source: &Bundle, file: &str) -> Option<String> {
    let path = BundlePath::new(file).ok()?;
    let mime = if path.extension() == "json" {
        "application/json"
    } else {
        "text/plain"
    };
    Some(format!(
        "data:{mime};base64,{}",
        STANDARD.encode(source.files.get(&path)?)
    ))
}

/// Returns the repaired copy, or the first file that could not be rewritten.
pub fn apply(source: &Bundle, changes: &Changes) -> Result<Bundle, String> {
    let mut out = source.clone();
    for (file, map) in changes {
        let fail = |e: String| format!("{}: {e}", file.as_str());
        let text = source.text(file).ok_or_else(|| fail("not text".into()))?;
        let new = match file.extension().as_str() {
            "css" => splint_css::rewrite(text, map),
            "js" | "mjs" => splint_js::rewrite(text, map).map_err(fail)?,
            _ => splint_html::rewrite(text, map, &|c| splint_css::rewrite(c, map), &|j| {
                splint_js::rewrite(j, map).unwrap_or_else(|_| j.to_owned())
            })
            .map_err(fail)?,
        };
        out.files.insert(file.clone(), new.into_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use splint_candidates::propose;

    #[test]
    fn repairs_a_copy_and_leaves_the_upload_untouched() {
        let p = |s: &str| BundlePath::new(s).unwrap();
        let mut source = Bundle::default();
        source.files.insert(
            p("index.html"),
            b"<script src=app.js></script><img src=A.png>".to_vec(),
        );
        source
            .files
            .insert(p("app.js"), b"fetch('d.json')".to_vec());
        source.files.insert(p("d.json"), b"{}".to_vec());
        source.files.insert(p("a.png"), vec![1]);
        let original = source.clone();
        let graph = splint_graph::build(&source);
        let proposals: Vec<_> = splint_diagnose::diagnose(&source, &graph)
            .iter()
            .map(|f| propose(&source, f))
            .collect();
        let fixed = apply(&source, &changes(&source, &proposals, &BTreeMap::new())).unwrap();
        assert_eq!(source, original);
        assert_eq!(
            fixed.text(&p("app.js")),
            Some("fetch('data:application/json;base64,e30=')")
        );
        assert!(fixed
            .text(&p("index.html"))
            .unwrap()
            .contains("src=\"a.png\""));
    }
}
