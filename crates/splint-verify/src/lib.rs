//! Replay the journey against a bundle: which steps work, which are broken, which are still open.
use serde::Serialize;
use splint_demand::{verdict, Atom, Requirement, Truth};
use splint_diagnose::{classify, finding_id};
use splint_graph::{Edge, Graph};
use splint_journey::Journey;
use splint_types::{Bundle, BundlePath, RefKind};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize)]
pub struct StepResult {
    pub title: String,
    pub page: String,
    pub truth: Truth,
    /// Finding ids that currently stand between this step and working.
    pub blockers: Vec<String>,
    pub resources: usize,
    /// Files in this step that could not be checked; a working verdict does not cover them.
    pub unchecked: Vec<String>,
}

/// Build one step's requirement. `open` names findings still awaiting a decision.
pub fn requirement(
    bundle: &Bundle,
    graph: &Graph,
    page: &BundlePath,
    open: &BTreeSet<String>,
) -> (Requirement, Vec<String>, usize) {
    if !bundle.files.contains_key(page) {
        return (
            vec![vec![Atom::Broken]],
            vec![format!("journey|{}", page.as_str())],
            0,
        );
    }
    let closure = graph.closure(page);
    let mut single = Requirement::new();
    let mut groups: BTreeMap<(BundlePath, u32), Vec<Atom>> = BTreeMap::new();
    let mut blockers = BTreeSet::new();
    let atom = |edge: &Edge, blockers: &mut BTreeSet<String>| match classify(bundle, edge) {
        None => Atom::Works,
        Some(_) => {
            let id = finding_id(&edge.from, &edge.reference.raw);
            blockers.insert(id.clone());
            if open.contains(&id) {
                Atom::Ask(id)
            } else {
                Atom::Broken
            }
        }
    };
    for file in &closure {
        for edge in graph.edges.get(file).into_iter().flatten() {
            // Links and connection hints do not decide whether a page renders.
            if matches!(edge.reference.kind, RefKind::Navigation | RefKind::Hint) {
                continue;
            }
            let a = atom(edge, &mut blockers);
            match edge.reference.group {
                Some(g) => groups.entry((file.clone(), g)).or_default().push(a),
                None => single.push(vec![a]),
            }
        }
    }
    single.extend(groups.into_values());
    (single, blockers.into_iter().collect(), closure.len())
}

pub fn replay(
    bundle: &Bundle,
    graph: &Graph,
    journey: &Journey,
    open: &BTreeSet<String>,
) -> (Vec<StepResult>, Vec<Requirement>) {
    let mut steps = Vec::new();
    let mut reqs = Vec::new();
    for s in &journey.steps {
        let (req, mut blockers, resources) = match BundlePath::new(&s.page) {
            Ok(p) => requirement(bundle, graph, &p, open),
            Err(_) => (vec![vec![Atom::Broken]], Vec::new(), 0),
        };
        let truth = verdict(&req);
        if truth == Truth::Works {
            blockers.clear();
        }
        let closure = BundlePath::new(&s.page)
            .map(|p| graph.closure(&p))
            .unwrap_or_default();
        let unchecked = graph
            .issues
            .iter()
            .filter(|i| closure.iter().any(|f| f.as_str() == i.file))
            .map(|i| i.file.clone())
            .collect();
        steps.push(StepResult {
            title: s.title.clone(),
            page: s.page.clone(),
            truth,
            blockers,
            resources,
            unchecked,
        });
        reqs.push(req);
    }
    (steps, reqs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use splint_journey::Step;
    #[test]
    fn alternative_source_keeps_step_working() {
        let mut b = Bundle::default();
        let p = |s: &str| BundlePath::new(s).unwrap();
        b.files.insert(
            p("index.html"),
            b"<video><source src=a.webm><source src=a.mp4></video>".to_vec(),
        );
        b.files.insert(p("a.mp4"), vec![0]);
        let g = splint_graph::build(&b);
        let j = Journey {
            steps: vec![Step {
                title: "t".into(),
                page: "index.html".into(),
            }],
            origin: String::new(),
        };
        assert_eq!(
            replay(&b, &g, &j, &BTreeSet::new()).0[0].truth,
            Truth::Works
        );
    }
}
