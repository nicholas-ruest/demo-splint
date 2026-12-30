//! Seal one page into a single document that cannot reach the network.
use base64::{engine::general_purpose::STANDARD, Engine};
use splint_diagnose::classify;
use splint_graph::{Edge, Graph};
use splint_path::Target;
use splint_types::{Bundle, BundlePath, RefKind};
use std::collections::BTreeMap;

pub const CSP: &str = "default-src 'none'; script-src 'unsafe-inline' data:; style-src 'unsafe-inline' data:; img-src data:; font-src data:; media-src data:; connect-src data:";
const MAX_PREVIEW: usize = 6 << 20;

fn mime(path: &BundlePath) -> &'static str {
    match path.extension().as_str() {
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

fn data_url(bundle: &Bundle, graph: &Graph, path: &BundlePath, depth: u8) -> Option<String> {
    let bytes = bundle.files.get(path)?;
    let body = if path.extension() == "css" && depth < 4 {
        let changes = inlined(bundle, graph, graph.edges.get(path), depth + 1);
        splint_css::rewrite(bundle.text(path)?, &changes).into_bytes()
    } else {
        bytes.clone()
    };
    Some(format!("data:{};base64,{}", mime(path), STANDARD.encode(body)))
}

fn inlined(bundle: &Bundle, graph: &Graph, edges: Option<&Vec<Edge>>, depth: u8) -> BTreeMap<String, Option<String>> {
    edges
        .into_iter()
        .flatten()
        // Only references that really load offline are inlined, so an unrepaired page
        // previews as broken as it is.
        .filter(|e| e.reference.kind != RefKind::Navigation)
        .filter_map(|e| {
            let loaded = match (&e.target, classify(bundle, e)) {
                (Target::Local { path, .. }, None) => data_url(bundle, graph, path, depth),
                (Target::Inline, None) => return None,
                // A broken reference loads nothing, without even trying the network.
                _ => Some("data:,".to_owned()),
            };
            Some((e.reference.raw.clone(), Some(loaded?)))
        })
        .collect()
}

/// Limits: relative imports inside modules and run-time-built URLs stay unresolved (and blocked).
pub fn seal(bundle: &Bundle, graph: &Graph, page: &BundlePath) -> Result<String, String> {
    let html = bundle.text(page).ok_or("page is not available")?;
    let mut changes = inlined(bundle, graph, graph.edges.get(page), 0);
    // Links are inert: the filmstrip drives the journey.
    for e in graph.edges.get(page).into_iter().flatten() {
        if e.reference.kind == RefKind::Navigation {
            changes.insert(e.reference.raw.clone(), None);
        }
    }
    // Fetches made by included scripts resolve against this page.
    let mut script_changes = BTreeMap::new();
    for file in graph.closure(page) {
        if matches!(file.extension().as_str(), "js" | "mjs") {
            let map = inlined(bundle, graph, graph.edges.get(&file), 0);
            if let (false, Some(text), Some(raw)) = (map.is_empty(), bundle.text(&file), changes_key(graph, page, &file)) {
                if let Ok(js) = splint_js::rewrite(text, &map) {
                    script_changes.insert(raw, Some(format!("data:text/javascript;base64,{}", STANDARD.encode(js))));
                }
            }
        }
    }
    changes.extend(script_changes);
    let mut out = splint_html::rewrite(html, &changes)?;
    if let Ok(scan) = splint_html::scan(&out) {
        for css in scan.inline_css {
            out = out.replacen(&css, &splint_css::rewrite(&css, &changes), 1);
        }
    }
    let sealed = format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">\n{out}");
    if sealed.len() > MAX_PREVIEW {
        return Err("page is too large to preview".into());
    }
    Ok(sealed)
}

/// A script-free copy of a sealed page.
pub fn still(sealed: &str) -> Result<String, String> {
    splint_html::strip_scripts(sealed)
}

fn changes_key(graph: &Graph, page: &BundlePath, script: &BundlePath) -> Option<String> {
    graph.edges.get(page)?.iter().find_map(|e| match &e.target {
        Target::Local { path, .. } if path == script => Some(e.reference.raw.clone()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inlines_and_blocks_network() {
        let mut b = Bundle::default();
        let p = |s: &str| BundlePath::new(s).unwrap();
        b.files.insert(p("index.html"), b"<link rel=stylesheet href=a.css><script src=app.js></script>".to_vec());
        b.files.insert(p("a.css"), b"b{background:url(x.png)}".to_vec());
        b.files.insert(p("x.png"), vec![1, 2]);
        b.files.insert(p("app.js"), b"fetch('d.json')".to_vec());
        b.files.insert(p("d.json"), b"{}".to_vec());
        let s = seal(&b, &splint_graph::build(&b), &p("index.html")).unwrap();
        assert!(s.starts_with("<meta") && s.contains("default-src 'none'"));
        assert!(!s.contains("href=\"a.css\"") && !s.contains("src=\"app.js\""));
    }
}
