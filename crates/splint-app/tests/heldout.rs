//! Held-out behaviour tests: an independent "museum kiosk" demo, public APIs only.
use splint_app::{sample, View, Workspace};
use splint_candidates::Fix;
use splint_demand::Truth;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in entries {
        w.start_file(*name, SimpleFileOptions::default()).unwrap();
        w.write_all(body).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn unzip(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

// No demo-journey.json and one wrapping folder: the path is inferred from links.
const KIOSK: &[(&str, &[u8])] = &[
    (
        "atlas-kiosk/index.html",
        br#"<!doctype html><title>Atlas</title>
<link rel="preconnect" href="https://fonts.invalid.example">
<link rel="stylesheet" href="/theme/base.css">
<img src="media\crest.svg" alt="crest">
<a href="screens/rooms.html">Rooms</a>"#,
    ),
    (
        "atlas-kiosk/screens/rooms.html",
        br#"<!doctype html><title>Rooms</title>
<style>h1{background:url(../Media/Tile.png)}</style>
<h1>Rooms</h1><ul id="r"></ul>
<script src="../lib/list.js"></script>
<a href="floor/plan.html">Plan</a>"#,
    ),
    (
        "atlas-kiosk/screens/floor/plan.html",
        br#"<!doctype html><title>Plan</title>
<h1>Plan</h1>
<script src="https://cdn.invalid.example/qr.min.js"></script>"#,
    ),
    (
        "atlas-kiosk/theme/base.css",
        b"@font-face{font-family:K;src:url(../type/Kiosk.woff2)}body{margin:0}",
    ),
    ("atlas-kiosk/type/kiosk.woff2", b"font"),
    (
        "atlas-kiosk/media/crest.svg",
        b"<svg xmlns='http://www.w3.org/2000/svg'/>",
    ),
    ("atlas-kiosk/media/tile.png", b"png"),
    (
        "atlas-kiosk/lib/list.js",
        b"fetch('http://127.0.0.1:9000/rooms.json').catch(function(){});",
    ),
    ("atlas-kiosk/lib/qr-7.js", b"window.qr=1;"),
    ("atlas-kiosk/store/rooms.json", b"[]"),
];

fn open() -> Workspace {
    Workspace::import(&zip_of(KIOSK)).unwrap()
}

/// Export as the browser does: after the secret judge has answered. These bundles hold none.
fn exported(w: &mut Workspace) -> (Vec<u8>, String) {
    w.judge_secrets(vec![false; w.secret_candidates().len()])
        .unwrap();
    w.export().unwrap()
}

fn all_work(v: &View) -> bool {
    v.after.iter().all(|s| s.truth == Truth::Works)
}

/// Accept the first offered option for every question, as the guided UI would.
fn repair(w: &mut Workspace) -> usize {
    for n in 0..20 {
        let v = w.view().unwrap();
        let Some(id) = v.questions.first() else {
            return n;
        };
        let p = v.proposals.iter().find(|p| &p.finding.id == id).unwrap();
        w.decide(id, p.options[0].clone()).unwrap();
    }
    panic!("questions never ran out");
}

#[test]
fn inferred_journey_asks_only_about_ambiguous_references() {
    let v = open().view().unwrap();
    assert_eq!(v.journey_origin, "inferred");
    let pages: Vec<_> = v.after.iter().map(|s| s.page.as_str()).collect();
    assert_eq!(
        pages,
        [
            "index.html",
            "screens/rooms.html",
            "screens/floor/plan.html"
        ]
    );
    assert!(
        v.before.iter().all(|s| s.truth != Truth::Works),
        "{:?}",
        v.before
    );
    assert_eq!(
        v.after[0].truth,
        Truth::Works,
        "rooted, backslash and case faults have one reading"
    );
    assert_eq!(
        v.questions.len(),
        2,
        "loopback data and CDN script: {:?}",
        v.questions
    );
    assert!(v.decided.is_empty());
}

#[test]
fn repaired_export_reimports_clean() {
    let mut w = open();
    assert_eq!(repair(&mut w), 2);
    assert!(all_work(&w.view().unwrap()));
    let (zip, receipt) = exported(&mut w);
    let list = unzip(&zip, "lib/list.js");
    // A path would still fail from a folder, so the data itself is built in.
    assert!(
        list.contains("data:application/json;base64,") && !list.contains("localhost"),
        "{list}"
    );
    assert!(unzip(&zip, "screens/floor/plan.html").contains("../../lib/qr-7.js"));
    assert!(unzip(&zip, "theme/base.css").contains("kiosk.woff2"));
    assert!(!unzip(&zip, "index.html").contains("fonts.invalid.example"));
    assert!(receipt.contains(&w.view().unwrap().source_sha256));
    let again = Workspace::import(&zip).unwrap().view().unwrap();
    assert!(
        again.before.iter().all(|s| s.truth == Truth::Works),
        "{:?}",
        again.before
    );
    assert!(again.proposals.is_empty(), "{:?}", again.proposals);
    assert_eq!(again.after.len(), 3);
}

#[test]
fn preview_is_sealed_and_shows_fault_then_repair() {
    let mut w = open();
    repair(&mut w);
    for step in 0..3 {
        let html = w.preview(step, true).unwrap();
        assert!(html.contains("default-src 'none'"));
        assert!(
            !html.contains("cdn.invalid.example") && !html.contains("127.0.0.1"),
            "{html}"
        );
        assert!(!w.thumbnail(step, true).unwrap().contains("<script"));
    }
    assert!(w.preview(0, false).unwrap() != w.preview(0, true).unwrap());
    assert!(w.preview(3, true).is_err());
}

#[test]
fn hostile_and_unusable_archives_are_rejected() {
    let page: &[u8] = b"<p>hi";
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("not a zip", b"just some text".to_vec()),
        ("truncated", zip_of(KIOSK)[..100].to_vec()),
        ("empty", zip_of(&[])),
        (
            "traversal",
            zip_of(&[("index.html", page), ("../x.js", b"1")]),
        ),
        (
            "nested traversal",
            zip_of(&[("d/index.html", page), ("d/../../x", b"1")]),
        ),
        ("absolute", zip_of(&[("/index.html", page)])),
        (
            "backslash",
            zip_of(&[("index.html", page), ("a\\..\\b", b"1")]),
        ),
        ("no page", zip_of(&[("readme.txt", b"x")])),
        (
            "bad journey",
            zip_of(&[("index.html", page), ("demo-journey.json", b"{nope")]),
        ),
        (
            "journey escapes",
            zip_of(&[
                ("index.html", page),
                (
                    "demo-journey.json",
                    br#"{"steps":[{"title":"t","page":"../x.html"}]}"#,
                ),
            ]),
        ),
        ("oversized archive", vec![0; (8 << 20) + 1]),
        (
            "zip bomb",
            zip_of(&[("index.html", page), ("big.bin", &vec![0u8; 25 << 20])]),
        ),
    ];
    for (name, bytes) in cases {
        assert!(Workspace::import(&bytes).is_err(), "{name} was accepted");
    }
}

#[test]
fn too_many_files_and_symlinks_are_rejected() {
    let names: Vec<String> = (0..801).map(|i| format!("f{i}.html")).collect();
    let many: Vec<(&str, &[u8])> = names
        .iter()
        .map(|n| (n.as_str(), b"x".as_slice()))
        .collect();
    assert!(Workspace::import(&zip_of(&many)).is_err());
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    w.start_file("index.html", SimpleFileOptions::default())
        .unwrap();
    w.add_symlink("evil", "/etc/passwd", SimpleFileOptions::default())
        .unwrap();
    assert!(Workspace::import(&w.finish().unwrap().into_inner()).is_err());
}

#[test]
fn archive_with_two_entries_of_one_name_is_rejected() {
    let mut bytes = zip_of(&[("index.html", b"<p>one"), ("indey.html", b"<p>two")]);
    let mut i = 0;
    while i + 10 <= bytes.len() {
        if &bytes[i..i + 10] == b"indey.html" {
            bytes[i + 4] = b'x';
        }
        i += 1;
    }
    assert!(
        Workspace::import(&bytes).is_err(),
        "ambiguous duplicate entry silently accepted"
    );
}

#[test]
fn rejected_commands_preserve_accepted_state() {
    let mut w = open();
    let id = w.view().unwrap().questions[0].clone();
    w.decide(&id, Fix::Keep).unwrap();
    let saved = w.save().unwrap();
    let export = exported(&mut w);
    assert!(w
        .decide(
            &id,
            Fix::Point {
                target: "../../../etc/passwd".into()
            }
        )
        .is_err());
    assert!(w.decide("index.html|nothing", Fix::Remove).is_err());
    let other = Workspace::import(&sample::zip().unwrap())
        .unwrap()
        .save()
        .unwrap();
    let forged = saved.replace("\"keep\"", "\"point\",\"target\":\"/etc/passwd\"");
    assert_ne!(forged, saved);
    let future = saved.replace("\"version\":1", "\"version\":2");
    let huge = format!("{saved}{}", " ".repeat(2 << 20));
    for bad in [
        "",
        "null",
        "{",
        other.as_str(),
        forged.as_str(),
        future.as_str(),
        huge.as_str(),
    ] {
        assert!(w.restore(bad).is_err(), "accepted {:.80}", bad);
        assert_eq!(w.save().unwrap(), saved);
    }
    assert!(exported(&mut w) == export);
}

#[test]
fn partly_valid_session_is_not_partly_adopted() {
    let mut w = open();
    repair(&mut w);
    let saved = w.save().unwrap();
    let cut = saved
        .rfind("store/rooms.json")
        .map(|_| saved.replacen("qr-7.js", "gone.js", 1))
        .unwrap();
    assert_ne!(cut, saved);
    let mut fresh = open();
    let clean = fresh.save().unwrap();
    assert!(fresh.restore(&cut).is_err());
    assert_eq!(fresh.save().unwrap(), clean);
}

#[test]
fn save_restore_round_trips_including_undo() {
    let mut w = open();
    repair(&mut w);
    assert!(w.undo());
    let saved = w.save().unwrap();
    let mut fresh = open();
    fresh.restore(&saved).unwrap();
    assert_eq!(fresh.view().unwrap().decided, w.view().unwrap().decided);
    assert_eq!(fresh.view().unwrap().questions.len(), 1);
    assert!(exported(&mut fresh) == exported(&mut w));
    assert!(fresh.undo());
    assert!(fresh.view().unwrap().decided.is_empty());
    assert!(!fresh.undo());
}

#[test]
fn output_is_deterministic_regardless_of_entry_order() {
    let mut reversed = KIOSK.to_vec();
    reversed.reverse();
    let mut a = open();
    let mut b = Workspace::import(&zip_of(&reversed)).unwrap();
    assert_eq!(
        a.view().unwrap().source_sha256,
        b.view().unwrap().source_sha256
    );
    repair(&mut a);
    repair(&mut b);
    assert!(exported(&mut a) == exported(&mut b));
}

#[test]
fn removing_and_keeping_are_reported_honestly() {
    let mut w = open();
    let ids = w.view().unwrap().questions;
    w.decide(&ids[0], Fix::Remove).unwrap();
    w.decide(&ids[1], Fix::Keep).unwrap();
    let v = w.view().unwrap();
    assert!(v.questions.is_empty());
    assert!(!all_work(&v));
    assert!(v.removed.contains(&ids[0]));
    let (zip, receipt) = exported(&mut w);
    assert!(receipt.contains("\"Broken\""));
    let again = Workspace::import(&zip).unwrap().view().unwrap();
    assert!(again.before.iter().any(|s| s.truth != Truth::Works));
}

/// A step must not be reported as loading offline while it still pulls from the network.
#[test]
fn network_references_in_common_attributes_are_not_reported_as_working() {
    let cases = [
        (
            "img srcset",
            r#"<img srcset="https://cdn.invalid.example/a.png 2x" alt="">"#,
        ),
        (
            "video poster",
            r#"<video poster="https://cdn.invalid.example/p.png"></video>"#,
        ),
        (
            "style attribute",
            r#"<div style="background:url(https://cdn.invalid.example/b.png)">x</div>"#,
        ),
    ];
    let missed: Vec<&str> = cases
        .iter()
        .filter(|(_, html)| {
            let w = Workspace::import(&zip_of(&[("index.html", html.as_bytes())])).unwrap();
            w.view().unwrap().before[0].truth == Truth::Works
        })
        .map(|c| c.0)
        .collect();
    assert!(missed.is_empty(), "reported as loading offline: {missed:?}");
}
