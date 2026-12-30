//! Decision ledger aggregate. Invariant: only offered options are ever recorded.
use serde::{Deserialize, Serialize};
use splint_candidates::{Fix, Proposal};
use std::collections::BTreeMap;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum DecisionError {
    #[error("no open finding with id {0}")]
    UnknownFinding(String),
    #[error("that repair was not offered for {0}")]
    NotOffered(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Decided { id: String, fix: Fix },
    Undone { id: String },
}

#[derive(Clone, Debug, Default)]
pub struct Ledger {
    events: Vec<Event>,
}

impl Ledger {
    pub fn decide(
        &mut self,
        proposals: &[Proposal],
        id: &str,
        fix: Fix,
    ) -> Result<(), DecisionError> {
        let p = proposals
            .iter()
            .find(|p| p.finding.id == id)
            .ok_or_else(|| DecisionError::UnknownFinding(id.into()))?;
        if !p.options.contains(&fix) {
            return Err(DecisionError::NotOffered(id.into()));
        }
        self.events.push(Event::Decided { id: id.into(), fix });
        Ok(())
    }
    /// Reverts the most recent decision that is still in effect.
    pub fn undo(&mut self) -> Option<String> {
        let mut stack = Vec::new();
        for e in &self.events {
            match e {
                Event::Decided { id, .. } => stack.push(id.clone()),
                Event::Undone { .. } => {
                    stack.pop();
                }
            }
        }
        let id = stack.pop()?;
        self.events.push(Event::Undone { id: id.clone() });
        Some(id)
    }
    /// Current choice per finding: replay of the event log.
    pub fn choices(&self) -> BTreeMap<String, Fix> {
        let mut stack: Vec<(&String, &Fix)> = Vec::new();
        for e in &self.events {
            match e {
                Event::Decided { id, fix } => stack.push((id, fix)),
                Event::Undone { .. } => {
                    stack.pop();
                }
            }
        }
        stack
            .into_iter()
            .map(|(i, f)| (i.clone(), f.clone()))
            .collect()
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use splint_candidates::{propose, Proposal};
    use splint_types::{Bundle, BundlePath};

    fn proposals() -> Vec<Proposal> {
        let mut bundle = Bundle::default();
        bundle.files.insert(
            BundlePath::new("index.html").unwrap(),
            b"<img src=gone.png>".to_vec(),
        );
        let graph = splint_graph::build(&bundle);
        splint_diagnose::diagnose(&bundle, &graph)
            .iter()
            .map(|f| propose(&bundle, f))
            .collect()
    }

    #[test]
    fn records_only_offered_repairs_and_undo_restores_the_previous_choice() {
        let p = proposals();
        let id = p[0].finding.id.clone();
        let mut l = Ledger::default();
        assert_eq!(
            l.decide(&p, "missing", Fix::Keep),
            Err(DecisionError::UnknownFinding("missing".into()))
        );
        assert_eq!(
            l.decide(&p, &id, Fix::Point { target: "x".into() }),
            Err(DecisionError::NotOffered(id.clone()))
        );
        assert!(l.events().is_empty());
        l.decide(&p, &id, Fix::Keep).unwrap();
        l.decide(&p, &id, Fix::Remove).unwrap();
        assert_eq!(l.choices()[&id], Fix::Remove);
        assert_eq!(l.undo(), Some(id.clone()));
        assert_eq!(l.choices()[&id], Fix::Keep);
        l.undo();
        assert!(l.choices().is_empty() && l.undo().is_none());
    }
}
