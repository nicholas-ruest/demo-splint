//! Demand-driven necessity probe, adapted from the "necessary cell" definition of Farsight
//! (arXiv:2612.38503v1, 2026-12-23, Def. 2.2): an unknown is necessary only if two completions
//! differing in it can change the query answer. Here an unknown is an undecided repair and the
//! query is "does this journey step work?", a monotone AND-of-OR over resources.
//!
//! This is an adaptation to a small static formula, not an implementation of Farsight's SQL engine.
//! Cost: O(total atoms) per probe.
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Truth {
    Works,
    Broken,
    Open,
}

#[derive(Clone, Debug)]
pub enum Atom {
    Works,
    Broken,
    /// Unknown until the named decision is made; it can still go either way.
    Ask(String),
}

/// Satisfied when any alternative works.
pub type Clause = Vec<Atom>;
/// Satisfied when every clause is satisfied.
pub type Requirement = Vec<Clause>;

fn clause(c: &Clause) -> Truth {
    if c.iter().any(|a| matches!(a, Atom::Works)) {
        Truth::Works
    } else if c.iter().all(|a| matches!(a, Atom::Broken)) {
        Truth::Broken
    } else {
        Truth::Open
    }
}

pub fn verdict(r: &Requirement) -> Truth {
    let t: Vec<Truth> = r.iter().map(clause).collect();
    if t.contains(&Truth::Broken) {
        Truth::Broken
    } else if t.contains(&Truth::Open) {
        Truth::Open
    } else {
        Truth::Works
    }
}

/// Decisions that can still change at least one requirement's verdict.
///
/// Invariant: if the result is empty then no requirement is `Open`.
/// A decision shared across clauses is treated conservatively (it may be asked although a
/// cleverer joint analysis could skip it); it is never wrongly skipped.
pub fn necessary(requirements: &[Requirement]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for r in requirements {
        // A step already broken stays broken whatever else is decided.
        if verdict(r) != Truth::Open {
            continue;
        }
        for c in r.iter().filter(|c| clause(c) == Truth::Open) {
            out.extend(c.iter().filter_map(|a| match a {
                Atom::Ask(id) => Some(id.clone()),
                _ => None,
            }));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ask(s: &str) -> Atom {
        Atom::Ask(s.into())
    }
    #[test]
    fn prunes_satisfied_alternatives_and_dead_steps() {
        let satisfied = vec![vec![ask("a"), Atom::Works]];
        let dead = vec![vec![Atom::Broken], vec![ask("b")]];
        let open = vec![vec![ask("c")], vec![ask("d"), Atom::Broken]];
        assert_eq!(
            necessary(&[satisfied, dead, open])
                .into_iter()
                .collect::<Vec<_>>(),
            ["c", "d"]
        );
    }
    #[test]
    fn a_decision_needed_by_a_live_step_survives_a_dead_one() {
        assert!(necessary(&[
            vec![vec![Atom::Broken], vec![ask("x")]],
            vec![vec![ask("x")]]
        ])
        .contains("x"));
    }
}
