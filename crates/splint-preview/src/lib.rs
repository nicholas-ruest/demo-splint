//! Seal one page into a single document that cannot reach the network.
use base64::{engine::general_purpose::STANDARD, Engine};
use splint_diagnose::classify;
use splint_graph::Graph;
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

/// Inlines files once each and stops as soon as the expanded page would be too large.
struct Sealer<'a> {
    bundle: &'a Bundle,
    graph: &'a Graph,
    cache: BTreeMap<BundlePath, String>,
    spent: usize,
}

impl Sealer<'_> {
    fn charge(&mut self, bytes: usize) -> Result<(), String> {
        self.spent = self.spent.saturating_add(bytes);
        if self.spent > MAX_PREVIEW {
            return Err("page is too large to preview".into());
        }
        Ok(())
    }

    fn data_url(&mut self, path: &BundlePath, depth: u8) -> Result<String, String> {
        if let Some(done) = self.cache.get(path) {
            let done = done.clone();
            self.charge(done.len())?;
            return Ok(done);
        }
        let ext = path.extension();
        let text = self.bundle.text(path);
        let body = match text {
            Some(css) if ext == "css" && depth < 4 => {
                let changes = self.changes(path, depth + 1)?;
                splint_css::rewrite(css, &changes).into_bytes()
            }
            Some(js) if matches!(ext.as_str(), "js" | "mjs") => {
                let changes = self.changes(path, depth + 1)?;
                if changes.is_empty() {
                    js.as_bytes().to_vec()
                } else {
                    splint_js::rewrite(js, &changes)?.into_bytes()
                }
            }
            _ => self.bundle.files.get(path).cloned().unwrap_or_default(),
        };
        self.charge(body.len().saturating_mul(4) / 3)?;
        let url = format!("data:{};base64,{}", mime(path), STANDARD.encode(body));
        self.cache.insert(path.clone(), url.clone());
        Ok(url)
    }

    /// Only references that really load offline are inlined, so an unrepaired page previews
    /// as broken as it is. A broken one loads nothing, without even trying the network.
    fn changes(
        &mut self,
        file: &BundlePath,
        depth: u8,
    ) -> Result<BTreeMap<String, Option<String>>, String> {
        let graph = self.graph;
        let mut out: BTreeMap<String, Option<String>> = BTreeMap::new();
        for e in graph.edges.get(file).into_iter().flatten() {
            if e.reference.kind == RefKind::Navigation {
                continue;
            }
            // Every further use writes the inlined bytes again, so it is charged again.
            if let Some(Some(done)) = out.get(&e.reference.raw) {
                let bytes = done.len();
                self.charge(bytes)?;
                continue;
            }
            let loaded = match (&e.target, classify(self.bundle, e)) {
                (Target::Local { path, .. }, None) if depth < 6 => self.data_url(path, depth)?,
                (Target::Inline, None) => continue,
                _ => "data:,".to_owned(),
            };
            out.insert(e.reference.raw.clone(), Some(loaded));
        }
        Ok(out)
    }
}

/// The policy goes after any doctype, so the page keeps its rendering mode.
fn with_policy(html: &str) -> String {
    let meta = format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">");
    let start = html.len() - html.trim_start().len();
    let doctype = html[start..]
        .get(..9)
        .is_some_and(|d| d.eq_ignore_ascii_case("<!doctype"));
    let at = doctype
        .then(|| html[start..].find('>'))
        .flatten()
        .map_or(0, |i| start + i + 1);
    format!("{}{meta}{}", &html[..at], &html[at..])
}

/// Limits: run-time-built URLs stay unresolved (and blocked).
pub fn seal(bundle: &Bundle, graph: &Graph, page: &BundlePath) -> Result<String, String> {
    let html = bundle.text(page).ok_or("page is not available")?;
    let mut sealer = Sealer {
        bundle,
        graph,
        cache: BTreeMap::new(),
        spent: html.len(),
    };
    let changes = sealer.changes(page, 0)?;
    let out = splint_html::rewrite(
        html,
        &changes,
        &|c| splint_css::rewrite(c, &changes),
        &|j| splint_js::rewrite(j, &changes).unwrap_or_else(|_| j.to_owned()),
    )?;
    let sealed = with_policy(&splint_html::inert(&out)?);
    if sealed.len() > MAX_PREVIEW {
        return Err("page is too large to preview".into());
    }
    Ok(sealed)
}

/// A script-free copy of a sealed page.
pub fn still(sealed: &str) -> Result<String, String> {
    splint_html::strip_scripts(sealed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inlines_and_blocks_network() {
        let mut b = Bundle::default();
        let p = |s: &str| BundlePath::new(s).unwrap();
        b.files.insert(
            p("index.html"),
            b"<link rel=stylesheet href=a.css><script src=app.js></script>".to_vec(),
        );
        b.files
            .insert(p("a.css"), b"b{background:url(x.png)}".to_vec());
        b.files.insert(p("x.png"), vec![1, 2]);
        b.files.insert(p("app.js"), b"fetch('d.json')".to_vec());
        b.files.insert(p("d.json"), b"{}".to_vec());
        let s = seal(&b, &splint_graph::build(&b), &p("index.html")).unwrap();
        assert!(s.starts_with("<meta") && s.contains("default-src 'none'"));
        assert!(with_policy("<!DOCTYPE html><p>").starts_with("<!DOCTYPE html><meta"));
        assert!(!s.contains("href=\"a.css\"") && !s.contains("src=\"app.js\""));
    }
}
