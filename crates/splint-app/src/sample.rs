//! An original, synthetic trade-show demo with the faults that appear when a demo leaves its
//! author's laptop. "Harbourline" is fictional.
use splint_types::{Bundle, BundlePath};

macro_rules! files {
    ($($p:literal),+ $(,)?) => { &[$(($p, include_bytes!(concat!("../fixtures/sample/", $p)))),+] };
}

const FILES: &[(&str, &[u8])] = files![
    "demo-journey.json",
    "index.html",
    "pages/berths.html",
    "pages/forecast.html",
    "pages/handover.html",
    "css/Harbour.css",
    "js/berths.js",
    "data/berths.json",
    "Assets/chart.svg",
    "Assets/mark.svg",
    "Assets/plan.svg",
    "Assets/horn.wav",
    "vendor/tide-chart-2.js",
];

pub fn zip() -> Result<Vec<u8>, String> {
    let mut bundle = Bundle::default();
    for (name, bytes) in FILES {
        let path = BundlePath::new(name).map_err(|e| e.to_string())?;
        bundle.files.insert(path, bytes.to_vec());
    }
    splint_export::write_zip(&bundle).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use crate::Workspace;
    use splint_candidates::Fix;
    use splint_demand::Truth;

    fn open() -> Workspace {
        Workspace::import(&super::zip().unwrap()).unwrap()
    }

    #[test]
    fn sample_starts_broken_and_guided_repair_fixes_every_step() {
        let mut w = open();
        let first = w.view().unwrap();
        assert_eq!(first.after.len(), 4);
        assert!(first.before.iter().all(|s| s.truth != Truth::Works));
        assert_eq!(first.questions.len(), 3, "{:?}", first.questions);
        assert_eq!(
            first.skippable, 1,
            "the unused audio fallback is not asked about"
        );
        for _ in 0..10 {
            let v = w.view().unwrap();
            let Some(id) = v.questions.first() else { break };
            let p = v.proposals.iter().find(|p| &p.finding.id == id).unwrap();
            w.decide(id, p.options[0].clone()).unwrap();
        }
        let done = w.view().unwrap();
        assert!(
            done.after.iter().all(|s| s.truth == Truth::Works),
            "{:?}",
            done.after
        );
        assert!(w.export().is_err(), "export waits for the secret check");
        w.judge_secrets(vec![false; w.secret_candidates().len()])
            .unwrap();
        let (zip, receipt) = w.export().unwrap();
        assert!(receipt.contains("removed_dependencies"));
        // The exported archive must hold up when imported again.
        let again = Workspace::import(&zip).unwrap().view().unwrap();
        assert!(
            again.before.iter().all(|s| s.truth == Truth::Works),
            "{:?}",
            again.before
        );
    }

    #[test]
    fn preview_shows_the_fault_then_the_repair() {
        let w = open();
        let before = w.preview(0, false).unwrap();
        let after = w.preview(0, true).unwrap();
        assert!(!before.contains("data:text/css") && after.contains("data:text/css"));
        assert!(
            !after.contains("href=\"pages/berths.html\""),
            "links are inert in the preview"
        );
    }

    #[test]
    fn rejected_commands_and_restores_preserve_accepted_state() {
        let mut w = open();
        let saved = w.save().unwrap();
        let id = w.view().unwrap().questions[0].clone();
        assert!(w
            .decide(
                &id,
                Fix::Point {
                    target: "../../etc".into()
                }
            )
            .is_err());
        assert!(w.decide("nope", Fix::Keep).is_err());
        assert!(w.restore("{}").is_err());
        assert_eq!(w.save().unwrap(), saved);
        w.decide(&id, Fix::Keep).unwrap();
        let after = w.save().unwrap();
        assert!(w.undo());
        w.restore(&after).unwrap();
        assert_eq!(w.view().unwrap().decided.len(), 1);
    }
}
