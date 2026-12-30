//! Propose bounded repairs. A proposal is automatic only when exactly one reading is possible.
use serde::{Deserialize, Serialize};
use splint_diagnose::{Defect, Finding};
use splint_graph::Graph;
use splint_path::{relative, resolve, Target};
use splint_types::{Bundle, BundlePath, RefKind};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Fix {
    /// Point the reference at an existing bundle file.
    Point { target: String },
    /// Build an existing file into the reference, so it also works from a folder.
    Embed { file: String },
    /// Build in the answer the demo's server gave when it was recorded. `sha256` pins the
    /// exact redacted body the user saw.
    Recorded {
        endpoint: String,
        sha256: String,
        signed_in: bool,
        redacted: usize,
        /// Field names the ZIP's copy of this data has and the recorded answer lacks.
        lacks: Vec<String>,
    },
    /// Load a self-contained module script as a classic one, which a folder allows.
    Classic { target: String },
    /// Delete the dependency (analytics, preconnect, optional widgets).
    Remove,
    /// Leave the reference as it is and accept the failure.
    Keep,
}

#[derive(Clone, Debug, Serialize)]
pub struct Proposal {
    pub finding: Finding,
    pub options: Vec<Fix>,
    pub automatic: Option<Fix>,
}

fn point(finding: &Finding, to: &BundlePath) -> Fix {
    match finding.kind {
        RefKind::Data => Fix::Embed {
            file: to.as_str().to_owned(),
        },
        _ => {
            // `sprite.svg#icon` must keep its fragment.
            let suffix = finding
                .raw
                .find(['?', '#'])
                .map_or("", |at| &finding.raw[at..]);
            Fix::Point {
                target: format!("{}{suffix}", relative(&finding.base, to)),
            }
        }
    }
}

fn stem(name: &str) -> String {
    let base = name.split('.').next().unwrap_or(name);
    base.to_ascii_lowercase()
}

/// Requested file name, without query or fragment.
fn wanted_name(raw: &str) -> String {
    let path = raw.split(['?', '#']).next().unwrap_or(raw);
    path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned()
}

/// Every finding with its repairs, after ruling out conversions that other pages make unsafe.
pub fn propose_all(bundle: &Bundle, graph: &Graph) -> Vec<Proposal> {
    let mut out: Vec<Proposal> = splint_diagnose::diagnose(bundle, graph)
        .iter()
        .map(|f| propose(bundle, f))
        .collect();
    for p in &mut out {
        let base = p.finding.base.clone();
        let unsafe_to_wrap = |fix: &Fix| {
            matches!(fix, Fix::Classic { target }
                if matches!(resolve(&base, target), Target::Local { path, .. } if shared(graph, &path)))
        };
        if p.automatic.as_ref().is_some_and(unsafe_to_wrap) {
            p.automatic = None;
        }
        p.options.retain(|fix| !unsafe_to_wrap(fix));
    }
    out
}

/// Wrapping would break a classic tag that relies on the file's globals, and converting
/// two tags on one page would run a module twice that the browser runs once.
fn shared(graph: &Graph, file: &BundlePath) -> bool {
    graph.edges.values().any(|edges| {
        let uses = |kind: RefKind| {
            edges
                .iter()
                .filter(|e| {
                    e.reference.kind == kind
                        && matches!(&e.target, Target::Local { path, .. }
                            if path.as_str().eq_ignore_ascii_case(file.as_str()))
                })
                .count()
        };
        uses(RefKind::Script) > 0 || uses(RefKind::ModuleScript) > 1
    })
}

/// Offered only when the file is where the script tag says (capitals aside) and needs no module features.
fn classic(bundle: &Bundle, finding: &Finding, local: Option<&BundlePath>) -> Option<Fix> {
    if finding.kind != RefKind::ModuleScript {
        return None;
    }
    let want = local?.as_str();
    let mut same = bundle
        .files
        .keys()
        .filter(|k| k.as_str().eq_ignore_ascii_case(want));
    let first = same.next()?;
    let found = bundle.files.contains_key(local?).then(|| local.cloned());
    let target = match found.flatten() {
        Some(exact) => exact,
        None if same.next().is_none() => first.clone(),
        None => return None,
    };
    splint_js::self_contained(bundle.text(&target)?).then(|| Fix::Classic {
        target: relative(&finding.base, &target),
    })
}

pub fn propose(bundle: &Bundle, finding: &Finding) -> Proposal {
    let name = wanted_name(&finding.raw);
    let ext = name
        .rsplit_once('.')
        .map(|x| x.1.to_ascii_lowercase())
        .unwrap_or_default();
    let local = match resolve(&finding.base, &finding.raw) {
        Target::Local { path, .. } => Some(path),
        _ => None,
    };
    let exact: Vec<&BundlePath> = match (finding.defect, &local) {
        (Defect::RootedPath | Defect::Backslash | Defect::NeedsServer, Some(p)) => vec![p],
        (Defect::CaseMismatch, Some(p)) => bundle
            .files
            .keys()
            .filter(|k| k.as_str().eq_ignore_ascii_case(p.as_str()))
            .collect(),
        _ => Vec::new(),
    };
    let mut near: Vec<&BundlePath> = exact.clone();
    if near.is_empty() {
        near = bundle
            .files
            .keys()
            .filter(|k| k.file_name().eq_ignore_ascii_case(&name))
            .collect();
    }
    if near.is_empty() && !ext.is_empty() {
        // `lib.min.js` versus `lib-4.2.js`: same family, same type.
        let want = stem(&name);
        near = bundle
            .files
            .keys()
            .filter(|k| {
                k.extension() == ext
                    && (stem(k.file_name()).starts_with(&want)
                        || want.starts_with(&stem(k.file_name())))
            })
            .collect();
    }
    near.truncate(5);
    // Modules and workers are refused from a folder wherever they point.
    let module = matches!(finding.kind, RefKind::Module | RefKind::ModuleScript);
    if module {
        near.clear();
    }
    let mut options: Vec<Fix> = near.iter().map(|p| point(finding, p)).collect();
    let classic = classic(bundle, finding, local.as_ref());
    options.extend(classic.clone());
    let exact = if module { Vec::new() } else { exact };
    let automatic = match (exact.as_slice(), finding.defect) {
        ([one], _) => Some(point(finding, one)),
        // Connection hints never carry content.
        (_, Defect::RemoteOnline) if finding.kind == RefKind::Hint => Some(Fix::Remove),
        _ => None,
    };
    let automatic = automatic.or(classic);
    options.push(Fix::Remove);
    options.push(Fix::Keep);
    Proposal {
        finding: finding.clone(),
        options,
        automatic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn finding(file: &str, raw: &str, defect: Defect) -> Finding {
        let file = BundlePath::new(file).unwrap();
        Finding {
            id: splint_diagnose::finding_id(&file, raw),
            base: file.clone(),
            file,
            raw: raw.into(),
            kind: RefKind::Script,
            group: None,
            defect,
        }
    }
    #[test]
    fn script_fetch_repair_is_relative_to_the_page() {
        let mut b = Bundle::default();
        b.files
            .insert(BundlePath::new("data/Rooms.json").unwrap(), vec![]);
        let mut f = finding("js/app.js", "data/rooms.json", Defect::CaseMismatch);
        f.base = BundlePath::new("index.html").unwrap();
        f.kind = RefKind::Data;
        assert_eq!(
            propose(&b, &f).automatic,
            Some(Fix::Embed {
                file: "data/Rooms.json".into()
            })
        );
    }
    #[test]
    fn unique_exact_is_automatic_and_similar_is_not() {
        let mut b = Bundle::default();
        for n in ["js/App.js", "vendor/chart-4.js"] {
            b.files.insert(BundlePath::new(n).unwrap(), vec![]);
        }
        let case = propose(
            &b,
            &finding("pages/a.html", "../js/app.js", Defect::CaseMismatch),
        );
        assert_eq!(
            case.automatic,
            Some(Fix::Point {
                target: "../js/App.js".into()
            })
        );
        let cdn = propose(
            &b,
            &finding(
                "index.html",
                "https://c.example/chart.min.js",
                Defect::RemoteOnline,
            ),
        );
        assert_eq!(cdn.automatic, None);
        assert_eq!(
            cdn.options[0],
            Fix::Point {
                target: "vendor/chart-4.js".into()
            }
        );
    }
}
