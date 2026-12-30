//! Resource graph: every reference each bundle file makes, resolved as a browser would.
use serde::Serialize;
use splint_path::{resolve, Target};
use splint_types::{Bundle, BundlePath, RawRef, RefKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct Edge {
    pub from: BundlePath,
    pub base: BundlePath,
    pub reference: RawRef,
    pub target: Target,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ScanIssue {
    pub file: String,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub edges: BTreeMap<BundlePath, Vec<Edge>>,
    pub issues: Vec<ScanIssue>,
}

/// Script fetches resolve against the document, not the script file.
fn base_for(
    file: &BundlePath,
    reference: &RawRef,
    pages: &BTreeMap<BundlePath, BundlePath>,
) -> BundlePath {
    if reference.kind == RefKind::Data {
        if let Some(page) = pages.get(file) {
            return page.clone();
        }
    }
    file.clone()
}

pub fn build(bundle: &Bundle) -> Graph {
    let mut raw: BTreeMap<BundlePath, Vec<RawRef>> = BTreeMap::new();
    let mut issues = Vec::new();
    for path in bundle.files.keys() {
        let ext = path.extension();
        if !matches!(ext.as_str(), "html" | "htm" | "css" | "js" | "mjs") {
            continue;
        }
        let issue = |m: String| ScanIssue {
            file: path.as_str().into(),
            message: m,
        };
        let Some(text) = bundle.text(path) else {
            issues.push(issue("not UTF-8; references were not scanned".into()));
            continue;
        };
        let refs = match ext.as_str() {
            "css" => splint_css::scan(text),
            "js" | "mjs" => splint_js::scan(text).unwrap_or_else(|e| {
                issues.push(issue(format!("script did not parse: {e}")));
                Vec::new()
            }),
            _ => match splint_html::scan(text) {
                Ok(scan) => {
                    let mut refs = scan.refs;
                    refs.extend(scan.inline_css.iter().flat_map(|c| splint_css::scan(c)));
                    for js in &scan.inline_js {
                        // JSON and template blocks are data, not code.
                        match splint_js::scan(js) {
                            Ok(found) => refs.extend(found),
                            Err(_) if js.trim_start().starts_with(['{', '[', '<']) => {}
                            Err(e) => {
                                issues.push(issue(format!("inline script did not parse: {e}")))
                            }
                        }
                    }
                    refs
                }
                Err(e) => {
                    issues.push(issue(e));
                    Vec::new()
                }
            },
        };
        raw.insert(path.clone(), refs);
    }
    // First page that includes a script decides where its fetches resolve from.
    let mut pages = BTreeMap::new();
    for (file, refs) in raw.iter().filter(|(f, _)| f.extension().starts_with("htm")) {
        let scripts = [RefKind::Script, RefKind::ModuleScript];
        for r in refs.iter().filter(|r| scripts.contains(&r.kind)) {
            if let Target::Local { path, .. } = resolve(file, &r.raw) {
                pages.entry(path).or_insert_with(|| file.clone());
            }
        }
    }
    let edges = raw
        .into_iter()
        .map(|(file, refs)| {
            let es = refs
                .into_iter()
                .map(|reference| {
                    let base = base_for(&file, &reference, &pages);
                    let target = resolve(&base, &reference.raw);
                    Edge {
                        from: file.clone(),
                        base,
                        reference,
                        target,
                    }
                })
                .collect();
            (file, es)
        })
        .collect();
    Graph { edges, issues }
}

impl Graph {
    /// The page plus every subresource reachable without following navigation.
    pub fn closure(&self, page: &BundlePath) -> BTreeSet<BundlePath> {
        let mut seen = BTreeSet::new();
        let mut todo = vec![page.clone()];
        while let Some(file) = todo.pop() {
            if !seen.insert(file.clone()) {
                continue;
            }
            for e in self.edges.get(&file).into_iter().flatten() {
                if e.reference.kind != RefKind::Navigation {
                    if let Target::Local { path, .. } = &e.target {
                        todo.push(path.clone());
                    }
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fetch_resolves_against_page() {
        let mut b = Bundle::default();
        let p = |s: &str| BundlePath::new(s).unwrap();
        b.files.insert(
            p("index.html"),
            b"<script src=js/app.js></script><a href=next.html>n</a>".to_vec(),
        );
        b.files
            .insert(p("js/app.js"), b"fetch('data.json')".to_vec());
        b.files.insert(p("next.html"), b"<p>".to_vec());
        let g = build(&b);
        assert!(
            matches!(&g.edges[&p("js/app.js")][0].target, Target::Local { path, .. } if *path == p("data.json"))
        );
        assert!(!g.closure(&p("index.html")).contains(&p("next.html")));
    }
}
