//! Apply accepted repairs to a copy. Invariant: the source bundle is never mutated.
use base64::{engine::general_purpose::STANDARD, Engine};
use splint_candidates::{Fix, Proposal};
use splint_path::{resolve, Target};
use splint_types::{Bundle, BundlePath};
use std::collections::{BTreeMap, BTreeSet};

pub type Changes = BTreeMap<BundlePath, BTreeMap<String, Option<String>>>;

/// Human choices override automatic repairs; `Keep` changes nothing.
pub fn changes(
    source: &Bundle,
    proposals: &[Proposal],
    choices: &BTreeMap<String, Fix>,
    recorded: &BTreeMap<String, String>,
) -> Changes {
    let mut out = Changes::new();
    for p in proposals {
        let new = match choices.get(&p.finding.id).or(p.automatic.as_ref()) {
            Some(Fix::Point { target }) => Some(target.clone()),
            Some(Fix::Embed { file }) => match embed(source, file) {
                Some(url) => Some(url),
                None => continue,
            },
            Some(Fix::Classic { target }) => Some(target.clone()),
            Some(Fix::Recorded { sha256, .. }) => match recorded.get(sha256) {
                Some(body) => Some(format!(
                    "data:application/json;base64,{}",
                    STANDARD.encode(body)
                )),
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

/// Module scripts to convert: the tags to change in each page, and the files to wrap.
#[derive(Debug, Default, PartialEq)]
pub struct Classic {
    pub tags: BTreeMap<BundlePath, BTreeSet<String>>,
    pub files: BTreeSet<BundlePath>,
}

pub fn classic(proposals: &[Proposal], choices: &BTreeMap<String, Fix>) -> Classic {
    let mut out = Classic::default();
    for p in proposals {
        let fix = choices.get(&p.finding.id).or(p.automatic.as_ref());
        let Some(Fix::Classic { target }) = fix else {
            continue;
        };
        if let Target::Local { path, .. } = resolve(&p.finding.base, target) {
            out.files.insert(path);
            out.tags
                .entry(p.finding.file.clone())
                .or_default()
                .insert(target.clone());
        }
    }
    out
}

/// Returns the repaired copy, or the first file that could not be rewritten.
pub fn apply(source: &Bundle, changes: &Changes, classic: &Classic) -> Result<Bundle, String> {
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
    // Tags are matched by their repaired address, so this runs after the rewrites above.
    for (page, sources) in &classic.tags {
        let fail = |e: String| format!("{}: {e}", page.as_str());
        let text = out.text(page).ok_or_else(|| fail("not text".into()))?;
        let new = splint_html::classic_scripts(text, sources).map_err(fail)?;
        out.files.insert(page.clone(), new.into_bytes());
    }
    for file in &classic.files {
        let text = out
            .text(file)
            .ok_or_else(|| format!("{}: not text", file.as_str()))?;
        let new = splint_js::wrap_classic(text);
        out.files.insert(file.clone(), new.into_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use splint_candidates::propose;

    #[test]
    fn a_default_bundler_build_becomes_openable_from_a_folder() {
        let p = |s: &str| BundlePath::new(s).unwrap();
        let mut source = Bundle::default();
        source.files.insert(
            p("index.html"),
            b"<script type=\"module\" crossorigin src=\"/assets/app.js\"></script><link rel=\"stylesheet\" crossorigin href=\"./assets/app.css\">".to_vec(),
        );
        source
            .files
            .insert(p("assets/app.js"), b"const a = 1;".to_vec());
        source.files.insert(p("assets/app.css"), b"b{}".to_vec());
        let graph = splint_graph::build(&source);
        let proposals: Vec<_> = splint_diagnose::diagnose(&source, &graph)
            .iter()
            .map(|f| propose(&source, f))
            .collect();
        assert_eq!(proposals.len(), 2);
        let none = BTreeMap::new();
        let fixed = apply(
            &source,
            &changes(&source, &proposals, &none, &BTreeMap::new()),
            &classic(&proposals, &none),
        )
        .unwrap();
        let html = fixed.text(&p("index.html")).unwrap();
        assert!(
            !html.contains("module") && !html.contains("crossorigin"),
            "{html}"
        );
        assert!(
            html.contains("src=\"assets/app.js\"") && html.contains("defer"),
            "{html}"
        );
        assert!(fixed
            .text(&p("assets/app.js"))
            .unwrap()
            .starts_with("(function () {\n\"use strict\";"));
        let clean = splint_graph::build(&fixed);
        assert!(splint_diagnose::diagnose(&fixed, &clean).is_empty());
    }

    fn repair(files: &[(&str, &str)]) -> (Vec<Proposal>, Bundle) {
        let mut source = Bundle::default();
        for (n, body) in files {
            source
                .files
                .insert(BundlePath::new(n).unwrap(), body.as_bytes().to_vec());
        }
        let graph = splint_graph::build(&source);
        let proposals = splint_candidates::propose_all(&source, &graph);
        let none = BTreeMap::new();
        let fixed = apply(
            &source,
            &changes(&source, &proposals, &none, &BTreeMap::new()),
            &classic(&proposals, &none),
        )
        .unwrap();
        (proposals, fixed)
    }

    fn offers_classic(proposals: &[Proposal]) -> bool {
        proposals
            .iter()
            .flat_map(|p| &p.options)
            .any(|f| matches!(f, Fix::Classic { .. }))
    }

    #[test]
    fn never_wraps_a_shared_or_twice_included_script() {
        let module = "<script type=module src=app.js></script>";
        let (p, fixed) = repair(&[
            ("index.html", module),
            ("b.html", "<script src=app.js></script>"),
            ("app.js", "function go(){}"),
        ]);
        assert!(!offers_classic(&p));
        assert_eq!(
            fixed.text(&BundlePath::new("app.js").unwrap()),
            Some("function go(){}")
        );
        let twice =
            "<script type=module src=app.js></script><script type=module src=./app.js></script>";
        assert!(!offers_classic(
            &repair(&[("index.html", twice), ("app.js", "1")]).0
        ));
    }

    #[test]
    fn a_preload_does_not_hide_or_block_the_entry_script() {
        for rel in ["modulepreload", "preload as=script crossorigin"] {
            let html =
                format!("<link rel={rel} href=app.js><script type=module src=app.js></script>");
            let (p, fixed) = repair(&[("index.html", &html), ("app.js", "1")]);
            assert!(offers_classic(&p), "{rel}");
            let out = fixed.text(&BundlePath::new("index.html").unwrap()).unwrap();
            assert!(
                out.contains("defer") && !out.contains("type=module"),
                "{out}"
            );
        }
    }

    #[test]
    fn crossorigin_on_srcset_and_media_children_is_repaired() {
        for html in [
            "<img crossorigin srcset=\"a.png 1x\">",
            "<video crossorigin><source src=a.png></video>",
        ] {
            let (p, fixed) = repair(&[("index.html", html), ("a.png", "x")]);
            assert_eq!(p.len(), 1, "{html}");
            let out = fixed.text(&BundlePath::new("index.html").unwrap()).unwrap();
            assert!(!out.contains("crossorigin"), "{out}");
        }
    }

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
        let none = BTreeMap::new();
        let fixed = apply(
            &source,
            &changes(&source, &proposals, &none, &BTreeMap::new()),
            &classic(&proposals, &none),
        )
        .unwrap();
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
