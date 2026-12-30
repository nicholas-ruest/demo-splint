//! CSS tokenization with Mozilla/Servo `cssparser`, so comments and strings are never misread.
use cssparser::{Parser, ParserInput, Token};
use splint_types::{RawRef, RefKind};
use std::collections::BTreeMap;

struct Hit {
    start: usize,
    end: usize,
    url_form: bool,
    r: RawRef,
}

fn walk(p: &mut Parser<'_, '_>, hits: &mut Vec<Hit>, font: bool, group: &mut u32, depth: u8) {
    if depth > 32 {
        return;
    }
    let mut in_font = font;
    let mut import = false;
    loop {
        p.skip_whitespace();
        let start = p.position().byte_index();
        let Ok(token) = p.next_including_whitespace_and_comments().cloned() else {
            break;
        };
        let kind = if in_font {
            RefKind::Font
        } else if import {
            RefKind::Style
        } else {
            RefKind::Image
        };
        let grp = in_font.then_some(*group);
        match token {
            Token::AtKeyword(ref k) if k.eq_ignore_ascii_case("font-face") => {
                in_font = true;
                *group += 1;
            }
            Token::AtKeyword(ref k) if k.eq_ignore_ascii_case("import") => import = true,
            Token::UnquotedUrl(ref u) => {
                hits.push(Hit {
                    start,
                    end: p.position().byte_index(),
                    url_form: true,
                    r: RawRef {
                        raw: u.to_string(),
                        kind,
                        group: grp,
                        cors: false,
                    },
                });
                import = false;
            }
            Token::QuotedString(ref s) if import => {
                hits.push(Hit {
                    start,
                    end: p.position().byte_index(),
                    url_form: false,
                    r: RawRef {
                        raw: s.to_string(),
                        kind,
                        group: grp,
                        cors: false,
                    },
                });
                import = false;
            }
            Token::Function(ref f) if f.eq_ignore_ascii_case("url") => {
                let mut value = None;
                let _ = p.parse_nested_block(|i| {
                    value = i.expect_string().ok().map(|s| s.to_string());
                    while i.next().is_ok() {}
                    Ok::<_, cssparser::ParseError<'_, ()>>(())
                });
                if let Some(raw) = value {
                    hits.push(Hit {
                        start,
                        end: p.position().byte_index(),
                        url_form: true,
                        r: RawRef {
                            raw,
                            kind,
                            group: grp,
                            cors: false,
                        },
                    });
                }
                import = false;
            }
            Token::CurlyBracketBlock => {
                let block_font = in_font;
                let _ = p.parse_nested_block(|i| {
                    walk(i, hits, block_font, group, depth + 1);
                    Ok::<_, cssparser::ParseError<'_, ()>>(())
                });
                in_font = font;
            }
            Token::Function(_) | Token::ParenthesisBlock | Token::SquareBracketBlock => {
                let _ = p.parse_nested_block(|i| {
                    walk(i, hits, in_font, group, depth + 1);
                    Ok::<_, cssparser::ParseError<'_, ()>>(())
                });
            }
            _ => {}
        }
    }
}

fn hits(css: &str) -> Vec<Hit> {
    let mut input = ParserInput::new(css);
    let mut out = Vec::new();
    walk(&mut Parser::new(&mut input), &mut out, false, &mut 0, 0);
    out
}

pub fn scan(css: &str) -> Vec<RawRef> {
    hits(css).into_iter().map(|h| h.r).collect()
}

/// `None` becomes an empty data URL so the declaration stays syntactically valid.
pub fn rewrite(css: &str, changes: &BTreeMap<String, Option<String>>) -> String {
    let mut out = css.to_owned();
    for h in hits(css).into_iter().rev() {
        if let Some(change) = changes.get(&h.r.raw) {
            let new = change
                .as_deref()
                .unwrap_or("data:,")
                .replace('\\', "\\\\")
                .replace('"', "\\\"");
            let text = if h.url_form {
                format!("url(\"{new}\")")
            } else {
                format!("\"{new}\"")
            };
            out.replace_range(h.start..h.end, &text);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const CSS: &str = "@import 'a.css'; /* url(no.png) */ @font-face{src:url(f.woff2),url(\"f.woff\")} b{background:url(x.png);content:'url(no)'}";
    #[test]
    fn finds_only_real_urls() {
        let r = scan(CSS);
        assert_eq!(
            r.iter().map(|r| r.raw.as_str()).collect::<Vec<_>>(),
            ["a.css", "f.woff2", "f.woff", "x.png"]
        );
        assert_eq!(r[1].group, r[2].group);
        assert!(r[1].group.is_some() && r[3].group.is_none());
    }
    #[test]
    fn rewrites_in_place() {
        let out = rewrite(
            CSS,
            &BTreeMap::from([
                ("x.png".into(), Some("img/x.png".into())),
                ("a.css".into(), Some("b.css".into())),
            ]),
        );
        assert!(
            out.contains("url(\"img/x.png\")")
                && out.contains("@import \"b.css\"")
                && out.contains("content:'url(no)'")
        );
    }
}
