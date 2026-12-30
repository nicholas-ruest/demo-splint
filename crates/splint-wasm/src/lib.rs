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
