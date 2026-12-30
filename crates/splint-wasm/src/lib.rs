//! Thin browser facade: serialization only, no rules.
use splint_app::Workspace;
use wasm_bindgen::prelude::*;

fn js(e: impl ToString) -> JsError {
    JsError::new(&e.to_string())
}

#[wasm_bindgen]
pub struct Session(Workspace);

#[wasm_bindgen]
impl Session {
    #[wasm_bindgen(constructor)]
    pub fn new(zip: &[u8]) -> Result<Session, JsError> {
        Workspace::import(zip).map(Session).map_err(js)
    }
    /// The built-in synthetic broken demo, as a ZIP.
    pub fn sample_zip() -> Result<Vec<u8>, JsError> {
        splint_app::sample::zip().map_err(js)
    }
    pub fn view(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.view().map_err(js)?).map_err(js)
    }
    pub fn decide(&mut self, id: &str, fix_json: &str) -> Result<(), JsError> {
        let fix = serde_json::from_str(fix_json).map_err(js)?;
        self.0.decide(id, fix).map_err(js)
    }
    pub fn undo(&mut self) -> bool {
        self.0.undo()
    }
    pub fn preview(&self, step: usize, repaired: bool) -> Result<String, JsError> {
        self.0.preview(step, repaired).map_err(js)
    }
    pub fn thumbnail(&self, step: usize, repaired: bool) -> Result<String, JsError> {
        self.0.thumbnail(step, repaired).map_err(js)
    }
    /// Values the secret judge must look at, as a JSON array.
    pub fn secret_candidates(&self) -> Result<String, JsError> {
        serde_json::to_string(&self.0.secret_candidates()).map_err(js)
    }
    /// The judge's answers, one per candidate, as a JSON array of booleans.
    pub fn judge_secrets(&mut self, verdicts_json: &str) -> Result<(), JsError> {
        self.0
            .judge_secrets(serde_json::from_str(verdicts_json).map_err(js)?)
            .map_err(js)
    }
    pub fn mask_secrets(&mut self, mask: bool) {
        self.0.mask_secrets(mask);
    }
    pub fn keep_secret(&mut self, id: usize, keep: bool) {
        self.0.keep_secret(id, keep);
    }
    /// Read a browser recording; returns the capture document to inventory.
    pub fn open_recording(&mut self, har: &[u8]) -> Result<String, JsError> {
        self.0.open_recording(har).map_err(js)
    }
    /// Recorded answers for this demo's requests, given the recording's endpoint inventory.
    pub fn recorded_answers(&mut self, inventory_json: &str) -> Result<String, JsError> {
        serde_json::to_string(&self.0.recorded_answers(inventory_json).map_err(js)?).map_err(js)
    }
    /// Offer the redacted answers as repairs.
    pub fn attach_answers(&mut self, redacted_json: &str) -> Result<usize, JsError> {
        self.0.attach_answers(redacted_json).map_err(js)
    }
    /// Compare a copy of an export with the seal in its receipt.
    pub fn check_copy(receipt_json: &str, zip: &[u8]) -> Result<String, JsError> {
        serde_json::to_string(&splint_app::check_copy(receipt_json, zip).map_err(js)?).map_err(js)
    }
    pub fn export_zip(&self) -> Result<Vec<u8>, JsError> {
        Ok(self.0.export().map_err(js)?.0)
    }
    pub fn receipt(&self) -> Result<String, JsError> {
        Ok(self.0.export().map_err(js)?.1)
    }
    pub fn save(&self) -> Result<String, JsError> {
        self.0.save().map_err(js)
    }
    pub fn restore(&mut self, json: &str) -> Result<(), JsError> {
        self.0.restore(json).map_err(js)
    }
}

// Rejections construct `JsError`, which only exists in a browser; they are covered by web/e2e.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facade_serializes_the_workflow_without_adding_rules() {
        let zip = Session::sample_zip().ok().unwrap();
        let mut s = Session::new(&zip).ok().unwrap();
        assert!(s.view().ok().unwrap().contains("\"questions\""));
        assert!(!s.undo());
        let n: Vec<String> = serde_json::from_str(&s.secret_candidates().ok().unwrap()).unwrap();
        let clean = serde_json::to_string(&vec![false; n.len()]).unwrap();
        s.judge_secrets(&clean).ok().unwrap();
        assert!(s
            .preview(0, true)
            .ok()
            .unwrap()
            .contains("Content-Security-Policy"));
        assert_eq!(s.export_zip().ok().unwrap(), s.export_zip().ok().unwrap());
        let saved = s.save().ok().unwrap();
        assert!(s.restore(&saved).is_ok());
    }
}
