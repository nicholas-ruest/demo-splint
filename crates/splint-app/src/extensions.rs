//! Use cases backed by ruvnet libraries: recovering recorded server data, reviewing the export
//! for secrets and checking a sealed copy. The two JavaScript libraries are called by the view,
//! which only carries their input and output; every rule stays here.
use crate::Workspace;
use serde::{Deserialize, Serialize};
use splint_candidates::Fix;
use splint_recording::{digest, Answer, Recording};
use splint_secrets::Hit;
use splint_types::RefKind;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Recovery {
    recording: Option<Recording>,
    answers: Vec<Answer>,
    /// Redacted bodies by digest. Kept for the session so earlier choices stay valid.
    pub(crate) bodies: BTreeMap<String, String>,
}

#[derive(Serialize)]
pub struct SecretState {
    pub judged: bool,
    pub hits: Vec<Hit>,
    pub mask: Option<bool>,
    /// Binary files, which are not read.
    pub unread: Vec<String>,
}

/// An answer after the view ran it through the redactor.
#[derive(Deserialize)]
struct Redacted {
    raw: String,
    body: String,
    redacted: usize,
    /// Shapes site-harness inferred for the recorded answer and for the ZIP's own copy.
    shape: serde_json::Value,
    local_shape: Option<serde_json::Value>,
}

/// Field names of an inferred shape; a list is described by its items.
fn fields(shape: &serde_json::Value) -> BTreeSet<&str> {
    let shape = shape.get("items").unwrap_or(shape);
    shape["properties"]
        .as_object()
        .map(|m| m.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

/// A finding id without its query or fragment, which is where addresses carry keys.
pub(crate) fn without_query(id: &str) -> String {
    match id.find(['?', '#']) {
        Some(at) => format!("{}…", &id[..=at]),
        None => id.to_owned(),
    }
}

impl Workspace {
    pub(crate) fn review_again(&mut self) -> Result<(), String> {
        let bundle = self.repaired()?.bundle;
        self.review.update(&bundle);
        Ok(())
    }

    pub(crate) fn secrets(&self) -> SecretState {
        SecretState {
            judged: self.review.judged(),
            hits: self.review.hits(),
            mask: self.review.masking(),
            unread: self.review.unread().to_vec(),
        }
    }

    pub fn secret_candidates(&self) -> Vec<&str> {
        self.review.values()
    }

    pub fn judge_secrets(&mut self, verdicts: Vec<bool>) -> Result<(), String> {
        self.review.judge(verdicts)
    }

    pub fn mask_secrets(&mut self, mask: bool) {
        self.review.choose(mask);
    }

    pub fn keep_secret(&mut self, id: usize, keep: bool) {
        self.review.keep(id, keep);
    }

    pub fn open_recording(&mut self, har: &[u8]) -> Result<String, String> {
        let recording = Recording::parse(har).map_err(|e| e.to_string())?;
        let capture = recording.capture();
        self.recovery.recording = Some(recording);
        self.recovery.answers.clear();
        Ok(capture)
    }

    /// Requests made by scripts that are not already satisfied by the upload.
    fn wanted(&self) -> Vec<(String, String)> {
        let base = url::Url::parse("https://bundle.invalid/").ok();
        self.proposals
            .iter()
            .filter(|p| p.finding.kind == RefKind::Data)
            .filter_map(|p| {
                let address = base
                    .as_ref()?
                    .join(p.finding.base.as_str())
                    .ok()?
                    .join(&p.finding.raw.replace('\\', "/"))
                    .ok()?;
                Some((p.finding.raw.clone(), address.to_string()))
            })
            .collect()
    }

    pub fn recorded_answers(&mut self, inventory: &str) -> Result<Vec<Answer>, String> {
        let recording = self
            .recovery
            .recording
            .as_ref()
            .ok_or("open a recording first")?;
        self.recovery.answers = recording
            .answers(inventory, &self.wanted())
            .map_err(|e| e.to_string())?;
        // The data file the ZIP already holds for the same request, matched by name.
        let locals: Vec<Option<String>> = self
            .recovery
            .answers
            .iter()
            .map(|a| {
                let name = a.raw.split(['?', '#']).next()?.rsplit('/').next()?;
                self.source
                    .files
                    .keys()
                    .find(|k| k.file_name().eq_ignore_ascii_case(name))
                    .and_then(|k| self.source.text(k))
                    .map(str::to_owned)
            })
            .collect();
        for (answer, local) in self.recovery.answers.iter_mut().zip(locals) {
            answer.local = local;
        }
        Ok(self.recovery.answers.clone())
    }

    /// Returns how many findings gained a recorded repair. Nothing is applied automatically:
    /// putting server data into a handout is the user's call.
    pub fn attach_answers(&mut self, redacted_json: &str) -> Result<usize, String> {
        let redacted: Vec<Redacted> =
            serde_json::from_str(redacted_json).map_err(|e| e.to_string())?;
        let mut offers = BTreeMap::new();
        let mut bodies = BTreeMap::new();
        for r in redacted {
            let answer = self
                .recovery
                .answers
                .iter()
                .find(|a| a.raw == r.raw)
                .ok_or("that answer is not in the recording")?;
            serde_json::from_str::<serde_json::Value>(&r.body).map_err(|e| e.to_string())?;
            let sha256 = digest(&r.body);
            let lacks = r
                .local_shape
                .as_ref()
                .map(|local| {
                    fields(local)
                        .difference(&fields(&r.shape))
                        .map(|f| (*f).to_owned())
                        .collect()
                })
                .unwrap_or_default();
            offers.insert(
                r.raw,
                Fix::Recorded {
                    endpoint: answer.endpoint.clone(),
                    sha256: sha256.clone(),
                    signed_in: answer.signed_in,
                    redacted: r.redacted + answer.scrubbed,
                    lacks,
                },
            );
            bodies.insert(sha256, r.body);
        }
        self.recovery.bodies.extend(bodies);
        let mut gained = 0;
        for p in &mut self.proposals {
            if let Some(fix) = offers.get(&p.finding.raw) {
                if p.finding.kind == RefKind::Data {
                    p.options.retain(|o| !matches!(o, Fix::Recorded { .. }));
                    p.options.insert(0, fix.clone());
                    gained += 1;
                }
            }
        }
        // Every attached answer is a one-time import; the recording and its cookies are dropped.
        self.recovery.recording = None;
        self.recovery.answers.clear();
        Ok(gained)
    }

    /// Endpoints whose recorded answers are built into the current copy.
    pub(crate) fn recovered(&self) -> Vec<String> {
        let out: BTreeSet<String> = self
            .ledger
            .choices()
            .into_values()
            .filter_map(|f| match f {
                Fix::Recorded { endpoint, .. } => Some(endpoint),
                _ => None,
            })
            .collect();
        out.into_iter().collect()
    }
}

/// Check a copy of an export against its receipt. A copy re-zipped inside a folder also works.
pub fn check_copy(receipt: &str, zip: &[u8]) -> Result<splint_seal::Check, String> {
    let seal = splint_seal::from_receipt(receipt).map_err(|e| e.to_string())?;
    let mut best: Option<splint_seal::Check> = None;
    // Built-in data can make an export larger than the largest accepted upload.
    let limits = splint_intake::Limits {
        archive_bytes: 24 << 20,
        total_bytes: 64 << 20,
        ..Default::default()
    };
    for read in [splint_intake::read_zip, splint_intake::read_zip_verbatim] {
        let copy = read(zip, limits).map_err(|e| e.to_string())?;
        let report = splint_seal::check(&copy, &seal).map_err(|e| e.to_string())?;
        if best.as_ref().is_none_or(|b| report.matching > b.matching) {
            best = Some(report);
        }
    }
    best.ok_or_else(|| "nothing to check".into())
}
