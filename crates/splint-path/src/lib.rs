//! How a browser would resolve a reference when the demo is opened offline.
use splint_types::BundlePath;
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Resolves inside the bundle. `rooted` marks `/x` forms that break under a subfolder or file://.
    Local {
        path: BundlePath,
        rooted: bool,
        backslashed: bool,
    },
    Remote(String),
    Loopback(String),
    /// Needs no file: data:, blob:, mailto:, fragment.
    Inline,
    Invalid,
}

const BASE: &str = "https://bundle.invalid/";

pub fn resolve(from: &BundlePath, raw: &str) -> Target {
    let decoded = raw.trim().replace("&amp;", "&");
    let raw = decoded.as_str();
    if raw.is_empty() || raw.starts_with('#') {
        return Target::Inline;
    }
    let lower = raw.to_ascii_lowercase();
    if ["data:", "blob:", "mailto:", "tel:", "javascript:", "about:"]
        .iter()
        .any(|p| lower.starts_with(p))
    {
        return Target::Inline;
    }
    let backslashed = raw.contains('\\') && !raw.contains("://");
    let fixed = raw.replace('\\', "/");
    let Ok(url) = Url::parse(BASE)
        .and_then(|b| b.join(from.as_str()))
        .and_then(|b| b.join(&fixed))
    else {
        return Target::Invalid;
    };
    match url.host_str() {
        Some("bundle.invalid") => {
            let rooted = fixed.starts_with('/') && !fixed.starts_with("//");
            let mut decoded = percent_decode(url.path().trim_start_matches('/'));
            if decoded.is_empty() || decoded.ends_with('/') {
                decoded.push_str("index.html");
            }
            match BundlePath::new(&decoded) {
                Ok(path) => Target::Local {
                    path,
                    rooted,
                    backslashed,
                },
                Err(_) => Target::Invalid,
            }
        }
        Some("localhost" | "127.0.0.1" | "0.0.0.0" | "[::1]") => Target::Loopback(url.to_string()),
        Some(_) => Target::Remote(url.to_string()),
        None => Target::Invalid,
    }
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hexed = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hexed {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Shortest relative reference from one bundle file to another.
pub fn relative(from: &BundlePath, to: &BundlePath) -> String {
    let dir: Vec<&str> = from.as_str().split('/').collect();
    let dir = &dir[..dir.len() - 1];
    let dest: Vec<&str> = to.as_str().split('/').collect();
    let common = dir
        .iter()
        .zip(&dest[..dest.len() - 1])
        .take_while(|(a, b)| a == b)
        .count();
    let mut parts: Vec<String> = vec!["..".into(); dir.len() - common];
    parts.extend(dest[common..].iter().map(|s| {
        s.replace('%', "%25")
            .replace(' ', "%20")
            .replace('#', "%23")
            .replace('?', "%3F")
    }));
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(s: &str) -> BundlePath {
        BundlePath::new(s).unwrap()
    }
    #[test]
    fn classifies_targets() {
        let f = p("pages/a.html");
        assert_eq!(
            resolve(&f, "../img/x%20y.png?v=1"),
            Target::Local {
                path: p("img/x y.png"),
                rooted: false,
                backslashed: false
            }
        );
        assert!(matches!(
            resolve(&f, "/app.js"),
            Target::Local { rooted: true, .. }
        ));
        assert!(matches!(
            resolve(&f, "..\\a.css"),
            Target::Local {
                backslashed: true,
                ..
            }
        ));
        assert!(matches!(
            resolve(&f, "//cdn.example.com/x.js"),
            Target::Remote(_)
        ));
        assert!(matches!(
            resolve(&f, "http://localhost:3000/api"),
            Target::Loopback(_)
        ));
        assert_eq!(resolve(&f, "data:,x"), Target::Inline);
    }
    #[test]
    fn relative_round_trips() {
        for (a, b) in [
            ("pages/a.html", "img/x y.png"),
            ("index.html", "a/b/c.js"),
            ("a/b/c.html", "a/d.css"),
        ] {
            let r = relative(&p(a), &p(b));
            assert!(
                matches!(resolve(&p(a), &r), Target::Local { ref path, .. } if *path == p(b)),
                "{r}"
            );
        }
    }
}
