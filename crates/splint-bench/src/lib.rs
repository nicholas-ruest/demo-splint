//! Held-out ablation: ask only necessary decisions (candidate) versus ask every open one (baseline).
//! Preregistration lives in docs/preregistration.md, written before the held-out seed was run.
use serde::Serialize;
use splint_demand::{necessary, verdict, Atom, Requirement, Truth};
use std::collections::{BTreeMap, BTreeSet};

pub const DEV_SEED: u64 = 7;
pub const HELDOUT_SEED: u64 = 0x2026_1229;

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        // SplitMix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

#[derive(Clone)]
enum Slot {
    Fixed(bool),
    Var(usize),
}

struct Case {
    steps: Vec<Vec<Vec<Slot>>>,
    truth: Vec<bool>,
}

fn case(rng: &mut Rng) -> Case {
    let vars = 2 + rng.below(9) as usize;
    let truth = (0..vars).map(|_| rng.below(100) < 70).collect();
    let steps = (0..1 + rng.below(6))
        .map(|_| {
            (0..1 + rng.below(6))
                .map(|_| {
                    let width = if rng.below(100) < 30 {
                        2 + rng.below(2)
                    } else {
                        1
                    };
                    (0..width)
                        .map(|_| match rng.below(100) {
                            0..=34 => Slot::Fixed(true),
                            35..=41 => Slot::Fixed(false),
                            _ => Slot::Var(rng.below(vars as u64) as usize),
                        })
                        .collect()
                })
                .collect()
        })
        .collect();
    Case { steps, truth }
}

fn requirements(c: &Case, known: &BTreeMap<usize, bool>) -> Vec<Requirement> {
    c.steps
        .iter()
        .map(|s| {
            s.iter()
                .map(|cl| {
                    cl.iter()
                        .map(|a| match a {
                            Slot::Fixed(true) => Atom::Works,
                            Slot::Fixed(false) => Atom::Broken,
                            Slot::Var(v) => match known.get(v) {
                                Some(true) => Atom::Works,
                                Some(false) => Atom::Broken,
                                None => Atom::Ask(format!("{v:02}")),
                            },
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub seed: u64,
    pub cases: usize,
    pub baseline_questions: usize,
    pub candidate_questions: usize,
    pub reduction_percent: f64,
    pub verdict_mismatches: usize,
    pub passes_threshold: bool,
}

pub fn run(seed: u64, cases: usize) -> Report {
    let mut rng = Rng(seed);
    let (mut base, mut cand, mut bad) = (0, 0, 0);
    for _ in 0..cases {
        let c = case(&mut rng);
        let all: BTreeSet<usize> = c
            .steps
            .iter()
            .flatten()
            .flatten()
            .filter_map(|a| if let Slot::Var(v) = a { Some(*v) } else { None })
            .collect();
        base += all.len();
        let full: BTreeMap<usize, bool> = all.iter().map(|v| (*v, c.truth[*v])).collect();
        let expected: Vec<Truth> = requirements(&c, &full).iter().map(verdict).collect();
        let mut known = BTreeMap::new();
        loop {
            let reqs = requirements(&c, &known);
            let Some(id) = necessary(&reqs).into_iter().next() else {
                if reqs.iter().map(verdict).ne(expected.iter().copied()) {
                    bad += 1;
                }
                break;
            };
            let Ok(v) = id.parse::<usize>() else { break };
            known.insert(v, c.truth[v]);
            cand += 1;
        }
    }
    let reduction = if base == 0 {
        0.0
    } else {
        100.0 * (base - cand) as f64 / base as f64
    };
    Report {
        seed,
        cases,
        baseline_questions: base,
        candidate_questions: cand,
        reduction_percent: reduction,
        verdict_mismatches: bad,
        passes_threshold: bad == 0 && reduction >= 25.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dev_split_never_changes_a_verdict() {
        assert_eq!(run(DEV_SEED, 200).verdict_mismatches, 0);
    }
}
