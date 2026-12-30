//! Regressions for the independent review's hostile inputs: fail fast, never hang or trap.
use splint_app::Workspace;
use splint_types::{Bundle, BundlePath};
use std::time::{Duration, Instant};

fn workspace(files: &[(&str, String)]) -> Workspace {
    let mut b = Bundle::default();
    for (n, body) in files {
        b.files
            .insert(BundlePath::new(n).unwrap(), body.clone().into_bytes());
    }
    Workspace::import(&splint_export::write_zip(&b).unwrap()).unwrap()
}

fn bounded(w: &Workspace) {
    let start = Instant::now();
    let _ = w.preview(0, true);
    assert!(
        start.elapsed() < Duration::from_secs(20),
        "{:?}",
        start.elapsed()
    );
}

#[test]
fn chained_stylesheets_do_not_expand_exponentially() {
    let mut files = vec![("index.html", "<link rel=stylesheet href=0.css>".to_owned())];
    let names = ["0.css", "1.css", "2.css", "3.css", "4.css"];
    for (i, n) in names.iter().enumerate() {
        files.push((n, format!("b{{background:url({}.css)}}", i + 1).repeat(60)));
    }
    files.push(("5.css", "b{}".repeat(5000)));
    bounded(&workspace(&files));
}

#[test]
fn thousands_of_uses_of_a_large_file_stop_at_the_budget() {
    let w = workspace(&[
        ("index.html", "<img src=a.svg>".repeat(3000)),
        ("a.svg", "x".repeat(2 << 20)),
    ]);
    assert!(w.preview(0, true).is_err());
    bounded(&w);
}

#[test]
fn deeply_nested_script_is_reported_not_crashed() {
    let w = workspace(&[
        ("index.html", "<script src=a.js></script>".into()),
        ("a.js", "[".repeat(200_000)),
    ]);
    let v = w.view().unwrap();
    assert_eq!(v.after[0].unchecked, ["a.js"]);
}
