//! Workflow use cases. Every command either fully succeeds or leaves the accepted state untouched.
use serde::Serialize;
use splint_candidates::{propose_all, Fix, Proposal};
use splint_decisions::Ledger;
use splint_demand::{necessary, Truth};
use splint_graph::{Graph, ScanIssue};
use splint_journey::Journey;
use splint_types::{Bundle, BundlePath};
use splint_verify::{replay, StepResult};
use std::collections::BTreeSet;

mod extensions;
pub mod sample;
pub use extensions::{check_copy, SecretState};

pub struct Workspace {
    source: Bundle,
    source_sha: String,
    graph: Graph,
    journey: Journey,
    proposals: Vec<Proposal>,
    ledger: Ledger,
    recovery: extensions::Recovery,
    review: splint_secrets::Review,
}

#[derive(Serialize)]
pub struct View {
    pub source_sha256: String,
    pub files: usize,
    pub journey_origin: String,
    /// Steps of the untouched upload.
    pub before: Vec<StepResult>,
    /// Steps of the repaired copy.
    pub after: Vec<StepResult>,
    pub proposals: Vec<Proposal>,
    /// Undecided findings that can still change a step, in journey order.
    pub questions: Vec<String>,
    pub skippable: usize,
    pub automatic: usize,
    pub decided: std::collections::BTreeMap<String, Fix>,
    pub issues: Vec<ScanIssue>,
    pub removed: Vec<String>,
    pub secrets: SecretState,
}

struct Repaired {
    bundle: Bundle,
    graph: Graph,
    after: Vec<StepResult>,
    necessary: BTreeSet<String>,
    undecided: BTreeSet<String>,
}

impl Workspace {
    pub fn import(zip: &[u8]) -> Result<Self, String> {
        let source = splint_intake::read_zip(zip, Default::default()).map_err(|e| e.to_string())?;
        let graph = splint_graph::build(&source);
        let manifest = BundlePath::new("demo-journey.json").map_err(|e| e.to_string())?;
        let journey = match source.files.get(&manifest) {
            Some(_) => {
                splint_journey::parse(source.text(&manifest).ok_or("journey file is not UTF-8")?)
            }
            None => splint_journey::infer(&source, &graph),
        }
        .map_err(|e| e.to_string())?;
        let proposals = propose_all(&source, &graph);
        let mut workspace = Self {
            source_sha: source.digest(),
            source,
            graph,
            journey,
            proposals,
            ledger: Ledger::default(),
            recovery: Default::default(),
            review: Default::default(),
        };
        workspace.review_again()?;
        Ok(workspace)
    }

    fn repaired(&self) -> Result<Repaired, String> {
        let choices = self.ledger.choices();
        let changes = splint_patch::changes(
            &self.source,
            &self.proposals,
            &choices,
            &self.recovery.bodies,
        );
        let classic = splint_patch::classic(&self.proposals, &choices);
        let bundle = splint_patch::apply(&self.source, &changes, &classic)?;
        let graph = splint_graph::build(&bundle);
        let undecided: BTreeSet<String> = self
            .proposals
            .iter()
            .filter(|p| p.automatic.is_none() && !choices.contains_key(&p.finding.id))
            .map(|p| p.finding.id.clone())
            .collect();
        let (after, reqs) = replay(&bundle, &graph, &self.journey, &undecided);
        Ok(Repaired {
            necessary: necessary(&reqs),
            bundle,
            graph,
            after,
            undecided,
        })
    }

    pub fn view(&self) -> Result<View, String> {
        let r = self.repaired()?;
        let all: BTreeSet<String> = self
            .proposals
            .iter()
            .map(|p| p.finding.id.clone())
            .collect();
        let (before, _) = replay(&self.source, &self.graph, &self.journey, &all);
        let mut questions: Vec<String> = Vec::new();
        for id in r
            .after
            .iter()
            .filter(|s| s.truth == Truth::Open)
            .flat_map(|s| &s.blockers)
        {
            if r.necessary.contains(id) && !questions.contains(id) {
                questions.push(id.clone());
            }
        }
        Ok(View {
            source_sha256: self.source_sha.clone(),
            files: self.source.files.len(),
            journey_origin: self.journey.origin.clone(),
            before,
            skippable: r.undecided.len() - questions.len().min(r.undecided.len()),
            automatic: self
                .proposals
                .iter()
                .filter(|p| p.automatic.is_some())
                .count(),
            after: r.after,
            proposals: self.proposals.clone(),
            questions,
            decided: self.ledger.choices(),
            issues: self.graph.issues.clone(),
            removed: self.removed(),
            secrets: self.secrets(),
        })
    }

    pub fn decide(&mut self, id: &str, fix: Fix) -> Result<(), String> {
        let before = self.ledger.clone();
        self.ledger
            .decide(&self.proposals, id, fix)
            .map_err(|e| e.to_string())?;
        if let Err(e) = self.review_again() {
            self.ledger = before;
            return Err(e);
        }
        Ok(())
    }

    pub fn undo(&mut self) -> bool {
        let undone = self.ledger.undo().is_some();
        // Every state in the ledger's past has already been patched successfully.
        undone && self.review_again().is_ok()
    }

    pub fn preview(&self, step: usize, repaired: bool) -> Result<String, String> {
        let s = self.journey.steps.get(step).ok_or("no such step")?;
        let page = BundlePath::new(&s.page).map_err(|e| e.to_string())?;
        if !repaired {
            return splint_preview::seal(&self.source, &self.graph, &page);
        }
        let r = self.repaired()?;
        splint_preview::seal(&r.bundle, &r.graph, &page)
    }

    /// The same sealed page without scripts.
    pub fn thumbnail(&self, step: usize, repaired: bool) -> Result<String, String> {
        splint_preview::still(&self.preview(step, repaired)?)
    }

    /// Finding ids whose dependency the current repair deletes.
    fn removed(&self) -> Vec<String> {
        let choices = self.ledger.choices();
        self.proposals
            .iter()
            .filter(|p| choices.get(&p.finding.id).or(p.automatic.as_ref()) == Some(&Fix::Remove))
            .map(|p| p.finding.id.clone())
            .collect()
    }

    /// Repaired archive plus its receipt. Allowed with broken steps; the receipt says which.
    /// Refused until the secret check has run and any hit has been decided.
    pub fn export(&self) -> Result<(Vec<u8>, String), String> {
        let r = self.repaired()?;
        let bundle = self.review.release(&r.bundle)?;
        // Masking changes bytes after the repair was checked, so check the released copy too.
        let graph = splint_graph::build(&bundle);
        let (mut steps, _) = replay(&bundle, &graph, &self.journey, &BTreeSet::new());
        if let Some(broken) = steps
            .iter()
            .zip(&r.after)
            .find(|(now, was)| was.truth == Truth::Works && now.truth != Truth::Works)
        {
            return Err(format!(
                "masking would break the step \"{}\"; keep the value it needs",
                broken.0.title
            ));
        }
        for (step, was) in steps.iter_mut().zip(&r.after) {
            // Keep "still open" as the screen shows it, and leave keys out of the receipt.
            step.truth = was.truth;
            step.blockers = was
                .blockers
                .iter()
                .map(|b| extensions::without_query(b))
                .collect();
        }
        let zip = splint_export::write_zip(&bundle).map_err(|e| e.to_string())?;
        let repaired_sha = bundle.digest();
        let changed_files = bundle
            .files
            .iter()
            .filter(|(p, b)| self.source.files.get(*p) != Some(b))
            .map(|(p, _)| p.as_str().to_owned())
            .collect();
        let hits = self.review.hits();
        let seal = splint_seal::seal(&bundle);
        let (receipt, _) = splint_receipt::render(&splint_receipt::Receipt {
            schema: "demo-splint/receipt@2",
            source_sha256: &self.source_sha,
            repaired_sha256: &repaired_sha,
            journey_origin: &self.journey.origin,
            steps: &steps,
            changed_files,
            removed_dependencies: self
                .removed()
                .iter()
                .map(|id| extensions::without_query(id))
                .collect(),
            recovered_from_recording: self.recovered(),
            secret_like_values: hits.len(),
            secret_like_values_masked: if self.review.masking() == Some(true) {
                hits.iter().filter(|h| !h.kept).count()
            } else {
                0
            },
            files_not_checked_for_secrets: self.review.unread(),
            seal: &seal,
            method: "static replay with demand-driven repair questions",
            not_checked: splint_receipt::NOT_CHECKED,
        })?;
        Ok((zip, receipt))
    }

    pub fn save(&self) -> Result<String, String> {
        splint_session::encode(&splint_session::Saved {
            version: splint_session::VERSION,
            source_sha256: self.source_sha.clone(),
            journey: self.journey.clone(),
            events: self.ledger.events().to_vec(),
        })
        .map_err(|e| e.to_string())
    }

    /// Re-validates every saved decision before adopting any of it.
    pub fn restore(&mut self, json: &str) -> Result<(), String> {
        let saved = splint_session::decode(json, &self.source_sha).map_err(|e| e.to_string())?;
        splint_journey::validate(&saved.journey).map_err(|e| e.to_string())?;
        let mut ledger = Ledger::default();
        for e in saved.events {
            match e {
                splint_decisions::Event::Decided { id, fix } => ledger
                    .decide(&self.proposals, &id, fix)
                    .map_err(|e| e.to_string())?,
                splint_decisions::Event::Undone { .. } => {
                    ledger.undo();
                }
            }
        }
        let previous = (
            std::mem::replace(&mut self.ledger, ledger),
            std::mem::replace(&mut self.journey, saved.journey),
        );
        if let Err(e) = self.review_again() {
            (self.ledger, self.journey) = previous;
            return Err(e);
        }
        Ok(())
    }
}
