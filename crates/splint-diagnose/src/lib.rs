//! Classify why a reference will fail once the demo is offline and on someone else's machine.
use serde::Serialize;
use splint_graph::{Edge, Graph};
use splint_path::Target;
use splint_types::{Bundle, BundlePath, RefKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Defect {
    Missing,
    CaseMismatch,
    RootedPath,
    Backslash,
    RemoteOnline,
    Loopback,
    Unresolvable,
    /// Present, but browsers block it for a page opened from a folder.
    NeedsServer,
}

#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    /// Stable identity: the source file plus the reference text.
    pub id: String,
    pub file: BundlePath,
    /// Document the reference resolves against; differs from `file` for script fetches.
    pub base: BundlePath,
    pub raw: String,
    pub kind: RefKind,
    pub group: Option<u32>,
    pub defect: Defect,
}

pub fn finding_id(file: &BundlePath, raw: &str) -> String {
    format!("{}|{raw}", file.as_str())
}

pub fn classify(bundle: &Bundle, edge: &Edge) -> Option<Defect> {
    let navigation = edge.reference.kind == RefKind::Navigation;
    match &edge.target {
        Target::Inline => None,
        Target::Invalid => Some(Defect::Unresolvable),
        // An outbound link is a choice the presenter makes, not a page dependency.
        Target::Remote(_) | Target::Loopback(_) if navigation => None,
        Target::Remote(_) => Some(Defect::RemoteOnline),
        Target::Loopback(_) => Some(Defect::Loopback),
        Target::Local {
            path,
            rooted,
            backslashed,
        } => {
            if !bundle.files.contains_key(path) {
                let cased = bundle
                    .files
                    .keys()
                    .any(|k| k.as_str().eq_ignore_ascii_case(path.as_str()));
                Some(if cased {
                    Defect::CaseMismatch
                } else {
                    Defect::Missing
                })
            } else if edge.reference.cors
                || matches!(
                    edge.reference.kind,
                    RefKind::Data | RefKind::Module | RefKind::ModuleScript
                )
            {
                Some(Defect::NeedsServer)
            } else if *rooted {
                Some(Defect::RootedPath)
            } else {
                backslashed.then_some(Defect::Backslash)
            }
        }
    }
}

/// One finding per distinct (file, reference text).
pub fn diagnose(bundle: &Bundle, graph: &Graph) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let mut seen = std::collections::BTreeMap::new();
    for edge in graph.edges.values().flatten() {
        if let Some(defect) = classify(bundle, edge) {
            let id = finding_id(&edge.from, &edge.reference.raw);
            let r = &edge.reference;
            if let Some(&at) = seen.get(&id) {
                // A preload shares its address with the tag that matters; that tag decides.
                let first: &mut Finding = &mut out[at];
                if first.kind == RefKind::Hint {
                    first.kind = r.kind;
                    first.group = r.group;
                    first.defect = defect;
                }
            } else {
                seen.insert(id.clone(), out.len());
                out.push(Finding {
                    id,
                    file: edge.from.clone(),
                    base: edge.base.clone(),
                    raw: r.raw.clone(),
                    kind: r.kind,
                    group: r.group,
                    defect,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_each_defect() {
        let mut b = Bundle::default();
        let p = |s: &str| BundlePath::new(s).unwrap();
        b.files.insert(p("index.html"), b"<img src=Logo.png><img src=/a.png><img src=no.png><script src=https://c.example/x.js></script><a href=https://e.example>o</a>".to_vec());
        b.files.insert(p("logo.png"), vec![1]);
        b.files.insert(p("a.png"), vec![1]);
        let d: Vec<_> = diagnose(&b, &splint_graph::build(&b))
            .iter()
            .map(|f| f.defect)
            .collect();
        assert_eq!(
            d,
            [
                Defect::CaseMismatch,
                Defect::RootedPath,
                Defect::Missing,
                Defect::RemoteOnline
            ]
        );
    }
}
