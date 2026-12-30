//! HTML scanning and rewriting with Cloudflare's streaming rewriter `lol_html`.
use lol_html::html_content::ContentType;
use lol_html::{element, rewrite_str, text, RewriteStrSettings};
use splint_types::{RawRef, RefKind};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, PartialEq)]
pub struct HtmlScan {
    pub refs: Vec<RawRef>,
    pub inline_css: Vec<String>,
    pub inline_js: Vec<String>,
}

fn attrs(tag: &str, rel: &str, kind_attr: &str) -> Vec<(&'static str, RefKind)> {
    let module = kind_attr.eq_ignore_ascii_case("module");
    match tag {
        "script" => vec![(
            "src",
            if module {
                RefKind::ModuleScript
            } else {
                RefKind::Script
            },
        )],
        "img" => vec![("src", RefKind::Image)],
        "input" if kind_attr.eq_ignore_ascii_case("image") => vec![("src", RefKind::Image)],
        "a" => vec![("href", RefKind::Navigation)],
        "iframe" | "embed" => vec![("src", RefKind::Media)],
        "object" => vec![("data", RefKind::Media)],
        "video" => vec![("src", RefKind::Media), ("poster", RefKind::Image)],
        "audio" | "source" | "track" => vec![("src", RefKind::Media)],
        "link" if rel.contains("stylesheet") => vec![("href", RefKind::Style)],
        "link"
            // A preload only warms the cache; the script or import that uses it decides the step.
            if rel.contains("modulepreload")
                || rel.contains("preconnect")
                || rel.contains("prefetch")
                || rel.contains("preload")
                || rel.contains("icon") =>
        {
            vec![("href", RefKind::Hint)]
        }
        _ => Vec::new(),
    }
}

const SELECTOR: &str =
    "script, img, input, a, iframe, embed, object, video, audio, source, track, link";

fn srcset_urls(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').filter_map(|c| c.split_whitespace().next())
}

fn kind_of(el: &lol_html::html_content::Element<'_, '_>) -> Vec<(&'static str, RefKind)> {
    let rel = el
        .get_attribute("rel")
        .unwrap_or_default()
        .to_ascii_lowercase();
    attrs(
        &el.tag_name(),
        &rel,
        &el.get_attribute("type").unwrap_or_default(),
    )
}

pub fn scan(html: &str) -> Result<HtmlScan, String> {
    let refs = RefCell::new(Vec::new());
    let css = RefCell::new(vec![String::new()]);
    let js = RefCell::new(vec![String::new()]);
    let style_attrs = RefCell::new(Vec::new());
    let group = Cell::new(0u32);
    let cors_media = RefCell::new(BTreeSet::new());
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
                    let cors =
                        matches!(tag.as_str(), "script" | "link" | "img" | "video" | "audio")
                            && (el.has_attribute("crossorigin") || el.has_attribute("integrity"));
                    for (attr, kind) in kind_of(el) {
                        if let Some(raw) = el.get_attribute(attr) {
                            let group = (tag == "source").then(|| group.get()).filter(|g| *g > 0);
                            refs.borrow_mut().push(RawRef {
                                raw,
                                kind,
                                group,
                                cors,
                            });
                        }
                    }
                    Ok(())
                }),
                element!("video[crossorigin] source, video[crossorigin] track, audio[crossorigin] source", |el| {
                    if let Some(raw) = el.get_attribute("src") {
                        cors_media.borrow_mut().insert(raw);
                    }
                    Ok(())
                }),
                element!("img[srcset], source[srcset]", |el| {
                    let cors = el.has_attribute("crossorigin");
                    for url in srcset_urls(&el.get_attribute("srcset").unwrap_or_default()) {
                        refs.borrow_mut().push(RawRef {
                            raw: url.to_owned(),
                            kind: RefKind::Image,
                            group: None,
                            cors,
                        });
                    }
                    Ok(())
                }),
                element!("[style]", |el| {
                    style_attrs.borrow_mut().extend(el.get_attribute("style"));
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
    let clean = |v: Vec<String>| {
        v.into_iter()
            .filter(|s| !s.trim().is_empty())
            .collect::<Vec<_>>()
    };
    let mut inline_css = clean(css.into_inner());
    // A declaration list parses like a rule body, so the same CSS scanner applies.
    inline_css.extend(style_attrs.into_inner());
    let cors_media = cors_media.into_inner();
    let mut refs = refs.into_inner();
    for r in refs.iter_mut().filter(|r| cors_media.contains(&r.raw)) {
        r.cors = true;
    }
    Ok(HtmlScan {
        refs,
        inline_css,
        inline_js: clean(js.into_inner()),
    })
}

pub type Transform<'a> = &'a dyn Fn(&str) -> String;

/// `Some(new)` replaces a reference; `None` removes the element (or the link target).
/// `css` and `js` rewrite inline blocks at their parsed position, never by text search.
pub fn rewrite(
    html: &str,
    changes: &BTreeMap<String, Option<String>>,
    css: Transform<'_>,
    js: Transform<'_>,
) -> Result<String, String> {
    let buffer = RefCell::new(String::new());
    let inline = |t: &mut lol_html::html_content::TextChunk<'_>, f: Transform<'_>| {
        buffer.borrow_mut().push_str(t.as_str());
        if t.last_in_text_node() {
            let whole = std::mem::take(&mut *buffer.borrow_mut());
            t.replace(&f(&whole), ContentType::Html);
        } else {
            t.remove();
        }
    };
    let out = rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![
                element!(SELECTOR, |el| {
                    let tag = el.tag_name();
                    for (attr, _) in kind_of(el) {
                        let Some(raw) = el.get_attribute(attr) else {
                            continue;
                        };
                        let Some(change) = changes.get(&raw) else {
                            continue;
                        };
                        match change {
                            // Integrity hashes belong to the old remote bytes.
                            Some(new) => {
                                el.set_attribute(attr, new)?;
                                el.remove_attribute("integrity");
                                el.remove_attribute("crossorigin");
                            }
                            // Removing a remote subresource must not strip a link to the same URL.
                            None if tag == "a"
                                && (raw.contains("://") || raw.starts_with("//")) => {}
                            None if tag == "a" || attr == "poster" => el.remove_attribute(attr),
                            None => {
                                el.replace("<!-- removed by demo-splint -->", ContentType::Html)
                            }
                        }
                    }
                    Ok(())
                }),
                element!("img[srcset], source[srcset]", |el| {
                    let value = el.get_attribute("srcset").unwrap_or_default();
                    if srcset_urls(&value).any(|u| changes.contains_key(u)) {
                        let kept: Vec<String> = value
                            .split(',')
                            .filter_map(|candidate| {
                                let mut parts = candidate.split_whitespace();
                                let url = parts.next()?;
                                let url = match changes.get(url) {
                                    Some(new) => new.as_deref()?,
                                    None => url,
                                };
                                Some(
                                    std::iter::once(url)
                                        .chain(parts)
                                        .collect::<Vec<_>>()
                                        .join(" "),
                                )
                            })
                            .collect();
                        el.set_attribute("srcset", &kept.join(", "))?;
                        el.remove_attribute("crossorigin");
                    }
                    Ok(())
                }),
                // A repaired file cannot be fetched in CORS mode from a folder.
                element!("video[crossorigin], audio[crossorigin]", |el| {
                    if !changes.is_empty() {
                        el.remove_attribute("crossorigin");
                    }
                    Ok(())
                }),
                element!("[style]", |el| {
                    if let Some(style) = el.get_attribute("style") {
                        let new = css(&style);
                        if new != style {
                            el.set_attribute("style", &new)?;
                        }
                    }
                    Ok(())
                }),
                text!("style", |t| {
                    inline(t, css);
                    Ok(())
                }),
                text!("script", |t| {
                    inline(t, js);
                    Ok(())
                }),
            ],
            ..RewriteStrSettings::default()
        },
    )
    .map_err(|e| e.to_string());
    out
}

/// Turns the named module scripts into deferred classic scripts, which keeps their run order.
pub fn classic_scripts(html: &str, sources: &BTreeSet<String>) -> Result<String, String> {
    rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![element!("script[src]", |el| {
                let module = el
                    .get_attribute("type")
                    .is_some_and(|t| t.eq_ignore_ascii_case("module"));
                if module
                    && el
                        .get_attribute("src")
                        .is_some_and(|s| sources.contains(&s))
                {
                    el.remove_attribute("type");
                    el.remove_attribute("crossorigin");
                    el.remove_attribute("integrity");
                    el.set_attribute("defer", "")?;
                }
                Ok(())
            })],
            ..RewriteStrSettings::default()
        },
    )
    .map_err(|e| e.to_string())
}

/// For previews: links do nothing and the page cannot schedule its own navigation.
pub fn inert(html: &str) -> Result<String, String> {
    rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![
                element!("a[href], area[href]", |el| {
                    el.remove_attribute("href");
                    Ok(())
                }),
                element!("meta[http-equiv], base", |el| {
                    let refresh = el
                        .get_attribute("http-equiv")
                        .is_some_and(|v| v.eq_ignore_ascii_case("refresh"));
                    if refresh || el.tag_name() == "base" {
                        el.remove();
                    }
                    Ok(())
                }),
            ],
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
    fn rewrites_inline_blocks_in_place_and_srcset() {
        let c = BTreeMap::from([("a.png".to_owned(), Some("b.png".to_owned()))]);
        let upper = |s: &str| s.replace("x", "X");
        let out = rewrite(
            "<!-- x --><script>x</script><img srcset=\"a.png 1x, c.png 2x\">",
            &c,
            &upper,
            &upper,
        )
        .unwrap();
        assert!(
            out.contains("<!-- x --><script>X</script>") && out.contains("b.png 1x, c.png 2x"),
            "{out}"
        );
    }
    #[test]
    fn rewrites_and_removes() {
        let c = BTreeMap::from([
            ("A.js".to_owned(), Some("a.js".to_owned())),
            ("https://t.example/t.js".to_owned(), None),
        ]);
        let same = |s: &str| s.to_owned();
        let out = rewrite("<script src=\"A.js\" integrity=z></script><script src=\"https://t.example/t.js\"></script>", &c, &same, &same).unwrap();
        assert!(
            out.contains("src=\"a.js\"")
                && !out.contains("integrity")
                && !out.contains("t.example")
        );
    }
}
