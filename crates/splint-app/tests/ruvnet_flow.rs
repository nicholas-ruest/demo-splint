//! The three ruvnet-backed steps through the application boundary: success, rejection, and what
//! is lost without them. The JavaScript libraries are exercised for real in `web/src`; here their
//! output is written out so the Rust rules around them are tested natively.
use splint_app::{check_copy, sample, Workspace};
use splint_candidates::Fix;

const URL: &str = "http://localhost:8787/api/berths.json";

fn open() -> Workspace {
    Workspace::import(&sample::zip().unwrap()).unwrap()
}
fn clean(w: &mut Workspace) {
    w.judge_secrets(vec![false; w.secret_candidates().len()])
        .unwrap();
}
fn har() -> Vec<u8> {
    serde_json::json!({"log": {"entries": [{
        "request": {"method": "GET", "url": URL, "headers": []},
        "response": {"status": 200, "content": {"mimeType": "application/json", "text": "[{\"berth\":9}]"}},
    }]}})
    .to_string()
    .into_bytes()
}
fn inventory() -> &'static str {
    r#"{"endpoints":[{"method":"GET","path":"/api/berths.json","requestIds":[0],"auth":{"observed":false}}]}"#
}
fn recorded_option(w: &Workspace) -> Option<(String, Fix)> {
    w.view().unwrap().proposals.into_iter().find_map(|p| {
        p.options
            .iter()
            .find(|o| matches!(o, Fix::Recorded { .. }))
            .map(|o| (p.finding.id.clone(), o.clone()))
    })
}

#[test]
fn a_recorded_answer_is_offered_chosen_and_built_in() {
    let mut w = open();
    assert!(recorded_option(&w).is_none(), "nothing without a recording");
    w.open_recording(&har()).unwrap();
    let answers = w.recorded_answers(inventory()).unwrap();
    assert_eq!(answers[0].raw, URL);
    let redacted = serde_json::json!([{"raw": URL, "body": "[{\"berth\":9}]", "redacted": 0,
        "shape": {"items": {"properties": {"berth": {}}}},
        "local_shape": {"items": {"properties": {"berth": {}, "vessel": {}}}}}])
    .to_string();
    assert_eq!(w.attach_answers(&redacted).unwrap(), 1);
    let (id, fix) = recorded_option(&w).unwrap();
    assert!(matches!(&fix, Fix::Recorded { lacks, .. } if lacks == &["vessel"]));
    assert!(
        !w.view().unwrap().decided.contains_key(&id),
        "never automatic"
    );
    w.decide(&id, fix).unwrap();
    clean(&mut w);
    let (zip, receipt) = w.export().unwrap();
    assert!(receipt.contains("GET http://localhost:8787/api/berths.json"));
    assert!(check_copy(&receipt, &zip).unwrap().intact());
}

#[test]
fn answers_the_recording_does_not_hold_are_refused() {
    let mut w = open();
    assert!(w.recorded_answers(inventory()).is_err());
    assert!(w.open_recording(b"not a har").is_err());
    w.open_recording(&har()).unwrap();
    assert!(w.recorded_answers("{\"endpoints\":[]}").unwrap().is_empty());
    let forged =
        serde_json::json!([{"raw": URL, "body": "[]", "redacted": 0, "shape": {}}]).to_string();
    assert!(w.attach_answers(&forged).is_err());
    assert!(recorded_option(&w).is_none());
}

#[test]
fn secrets_block_the_export_until_decided() {
    let mut w = open();
    assert!(w.export().is_err(), "unjudged");
    let n = w.secret_candidates().len();
    assert!(n > 0);
    assert!(w.judge_secrets(vec![false; n + 1]).is_err());
    let mut verdicts = vec![false; n];
    verdicts[0] = true;
    w.judge_secrets(verdicts).unwrap();
    assert!(w.export().unwrap_err().contains("decide"));
    w.mask_secrets(true);
    let (_, receipt) = w.export().unwrap();
    assert!(receipt.contains("\"secret_like_values_masked\": 1"));
}

#[test]
fn masking_that_would_break_a_step_is_refused_and_keys_stay_out_of_the_receipt() {
    let mut files = splint_types::Bundle::default();
    let name = "Ab3Cd4Ef5Gh6Ij7Kl8Mn9Op0Qr1St2Uv3Wx4Yz5Ab6Cd7";
    // Percent-encoded, so it is not recognised as this file's own name.
    let written = format!("{name}%20x");
    let file = format!("{name} x");
    for (path, body) in [
        (
            "index.html",
            format!(
                "<img src={written}><script src=\"https://m.example/j?key=SECRETKEY123\"></script>"
            ),
        ),
        (file.as_str(), "x".into()),
    ] {
        files.files.insert(
            splint_types::BundlePath::new(path).unwrap(),
            body.into_bytes(),
        );
    }
    let mut w = Workspace::import(&splint_export::write_zip(&files).unwrap()).unwrap();
    let id = w.view().unwrap().questions[0].clone();
    w.decide(&id, Fix::Remove).unwrap();
    clean(&mut w);
    assert!(!w.export().unwrap().1.contains("SECRETKEY123"));
    let verdicts: Vec<bool> = w
        .secret_candidates()
        .iter()
        .map(|v| *v == written)
        .collect();
    w.judge_secrets(verdicts).unwrap();
    w.mask_secrets(true);
    assert!(w.export().unwrap_err().contains("would break"));
    let id = w.view().unwrap().secrets.hits[0].id;
    w.keep_secret(id, true);
    assert!(w.export().is_ok());
}

#[test]
fn a_changed_copy_is_named() {
    let mut w = open();
    clean(&mut w);
    let (_, receipt) = w.export().unwrap();
    let report = check_copy(&receipt, &sample::zip().unwrap()).unwrap();
    assert!(!report.intact());
    assert!(
        report.changed.iter().any(|f| f == "index.html"),
        "{report:?}"
    );
    assert!(check_copy("{}", &sample::zip().unwrap()).is_err());
}
