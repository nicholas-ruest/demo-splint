//! HTML scanning and rewriting with Cloudflare's streaming rewriter `lol_html`.
use lol_html::html_content::ContentType;
use lol_html::{element, rewrite_str, text, RewriteStrSettings};
use splint_types::{RawRef, RefKind};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

#[derive(Debug, Default, PartialEq)]
pub struct HtmlScan {
    pub refs: Vec<RawRef>,
    pub inline_css: Vec<String>,
    pub inline_js: Vec<String>,
}

fn attr_kind(tag: &str, rel: &str) -> Option<(&'static str, RefKind)> {
    Some(match tag {
        "script" => ("src", RefKind::Script),
        "img" => ("src", RefKind::Image),
        "a" => ("href", RefKind::Navigation),
        "iframe" => ("src", RefKind::Navigation),
        "video" | "audio" | "source" => ("src", RefKind::Media),
        "link" if rel.contains("stylesheet") => ("href", RefKind::Style),
        "link" if rel.contains("preconnect") || rel.contains("prefetch") || rel.contains("icon") => ("href", RefKind::Hint),
        _ => return None,
    })
}

const SELECTOR: &str = "script, img, a, iframe, video, audio, source, link";

pub fn scan(html: &str) -> Result<HtmlScan, String> {
    let refs = RefCell::new(Vec::new());
    let css = RefCell::new(vec![String::new()]);
    let js = RefCell::new(vec![String::new()]);
    let group = Cell::new(0u32);
    rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![
                element!("video, audio, picture", |_el| {
                    group.set(group.get() + 1);
                    Ok(())
                }),
                element!(SELECTOR, |el| {
                    let tag = el.tag_name();
                    let rel = el.get_attribute("rel").unwrap_or_default().to_ascii_lowercase();
                    if let Some((attr, kind)) = attr_kind(&tag, &rel) {
                        if let Some(raw) = el.get_attribute(attr) {
                            let group = (tag == "source").then(|| group.get()).filter(|g| *g > 0);
                            refs.borrow_mut().push(RawRef { raw, kind, group });
                        }
                    }
                    Ok(())
                }),
                text!("style", |t| {
                    let mut c = css.borrow_mut();
                    if let Some(last) = c.last_mut() {
                        last.push_str(t.as_str());
                    }
                    if t.last_in_text_node() {
                        c.push(String::new());
                    }
                    Ok(())
                }),
                text!("script", |t| {
                    let mut c = js.borrow_mut();
                    if let Some(last) = c.last_mut() {
                        last.push_str(t.as_str());
                    }
                    if t.last_in_text_node() {
                        c.push(String::new());
                    }
                    Ok(())
                }),
            ],
            ..RewriteStrSettings::default()
        },
    )
    .map_err(|e| e.to_string())?;
    let clean = |v: Vec<String>| v.into_iter().filter(|s| !s.trim().is_empty()).collect();
    Ok(HtmlScan { refs: refs.into_inner(), inline_css: clean(css.into_inner()), inline_js: clean(js.into_inner()) })
}

/// `Some(new)` replaces a reference; `None` removes the element (or the link target).
pub fn rewrite(html: &str, changes: &BTreeMap<String, Option<String>>) -> Result<String, String> {
    rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![element!(SELECTOR, |el| {
                let tag = el.tag_name();
                let rel = el.get_attribute("rel").unwrap_or_default().to_ascii_lowercase();
                let Some((attr, _)) = attr_kind(&tag, &rel) else { return Ok(()) };
                let Some(change) = el.get_attribute(attr).and_then(|r| changes.get(&r)) else { return Ok(()) };
                match change {
                    // Integrity hashes belong to the old remote bytes.
                    Some(new) => {
                        el.set_attribute(attr, new)?;
                        el.remove_attribute("integrity");
                        el.remove_attribute("crossorigin");
                    }
                    None if tag == "a" => el.remove_attribute(attr),
                    None => el.replace("<!-- removed by demo-splint -->", ContentType::Html),
                }
                Ok(())
            })],
            ..RewriteStrSettings::default()
        },
    )
    .map_err(|e| e.to_string())
}

/// Static copy for thumbnails, which are never allowed to run code.
pub fn strip_scripts(html: &str) -> Result<String, String> {
    rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![element!("script", |el| {
                el.remove();
                Ok(())
            })],
            ..RewriteStrSettings::default()
        },
    )
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scans_alternatives_and_inline() {
        let s = scan("<video><source src=a.webm><source src=a.mp4></video><style>b{}</style><script>fetch('x')</script>").unwrap();
        assert_eq!(s.refs.len(), 2);
        assert_eq!(s.refs[0].group, s.refs[1].group);
        assert_eq!((s.inline_css.len(), s.inline_js.len()), (1, 1));
    }
    #[test]
    fn rewrites_and_removes() {
        let c = BTreeMap::from([("A.js".to_owned(), Some("a.js".to_owned())), ("https://t.example/t.js".to_owned(), None)]);
        let out = rewrite("<script src=\"A.js\" integrity=z></script><script src=\"https://t.example/t.js\"></script>", &c).unwrap();
        assert!(out.contains("src=\"a.js\"") && !out.contains("integrity") && !out.contains("t.example"));
    }
}
