//! Apply accepted repairs to a copy. Invariant: the source bundle is never mutated.
use splint_candidates::{Fix, Proposal};
use splint_types::{Bundle, BundlePath};
use std::collections::BTreeMap;

pub type Changes = BTreeMap<BundlePath, BTreeMap<String, Option<String>>>;

/// Human choices override automatic repairs; `Keep` changes nothing.
pub fn changes(proposals: &[Proposal], choices: &BTreeMap<String, Fix>) -> Changes {
    let mut out = Changes::new();
    for p in proposals {
        let new = match choices.get(&p.finding.id).or(p.automatic.as_ref()) {
            Some(Fix::Point { target }) => Some(target.clone()),
            Some(Fix::Remove) => None,
            Some(Fix::Keep) | None => continue,
        };
        out.entry(p.finding.file.clone()).or_default().insert(p.finding.raw.clone(), new);
    }
    out
}

fn inline_blocks(html: String, changes: &BTreeMap<String, Option<String>>) -> String {
    let Ok(scan) = splint_html::scan(&html) else { return html };
    let mut out = html;
    for css in scan.inline_css {
        out = out.replacen(&css, &splint_css::rewrite(&css, changes), 1);
    }
    for js in scan.inline_js {
        if let Ok(new) = splint_js::rewrite(&js, changes) {
            out = out.replacen(&js, &new, 1);
        }
    }
    out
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
            _ => inline_blocks(splint_html::rewrite(text, map).map_err(fail)?, map),
        };
        out.files.insert(file.clone(), new.into_bytes());
    }
    Ok(out)
}
