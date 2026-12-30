//! Contract drift: the hand-written browser types must name exactly the fields Rust serializes.
use serde_json::Value;
use splint_app::{sample, Workspace};
use std::collections::BTreeSet;

fn declared(source: &str, name: &str) -> BTreeSet<String> {
    let at = source
        .find(&format!("interface {name} "))
        .expect("interface");
    let open = at + source[at..].find('{').expect("open");
    let mut depth = 0;
    let mut top = String::new();
    for c in source[open..].chars() {
        match c {
            '{' | '<' | '[' => depth += 1,
            '}' | '>' | ']' => depth -= 1,
            _ if depth == 1 => top.push(c),
            _ => {}
        }
        if depth == 0 {
            break;
        }
    }
    top.split(';')
        .filter_map(|f| f.split_once(':'))
        .map(|(k, _)| k.trim().to_owned())
        .collect()
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().expect("object").keys().cloned().collect()
}

#[test]
fn browser_types_match_serialized_view() {
    let ts = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/src/types.ts"
    ))
    .unwrap();
    let view = Workspace::import(&sample::zip().unwrap())
        .unwrap()
        .view()
        .unwrap();
    let json = serde_json::to_value(&view).unwrap();
    assert_eq!(declared(&ts, "View"), keys(&json));
    assert_eq!(declared(&ts, "Step"), keys(&json["after"][0]));
    assert_eq!(declared(&ts, "Proposal"), keys(&json["proposals"][0]));
    assert_eq!(
        declared(&ts, "Finding"),
        keys(&json["proposals"][0]["finding"])
    );
}
