//! The guided journey: the ordered pages a presenter will actually show.
use serde::{Deserialize, Serialize};
use splint_graph::Graph;
use splint_path::Target;
use splint_types::{Bundle, BundlePath, RefKind};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub title: String,
    pub page: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journey {
    pub steps: Vec<Step>,
    /// `authored` from demo-journey.json, or `inferred` from links.
    #[serde(default)]
    pub origin: String,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum JourneyError {
    #[error("journey needs between 1 and 30 steps")]
    Size,
    #[error("journey step page is not a safe bundle path: {0}")]
    Page(String),
    #[error("journey JSON is invalid: {0}")]
    Json(String),
    #[error("the bundle has no HTML page to present")]
    NoPage,
}

pub fn parse(json: &str) -> Result<Journey, JourneyError> {
    let mut j: Journey =
        serde_json::from_str(json).map_err(|e| JourneyError::Json(e.to_string()))?;
    validate(&j)?;
    j.origin = "authored".into();
    Ok(j)
}

pub fn validate(j: &Journey) -> Result<(), JourneyError> {
    if j.steps.is_empty() || j.steps.len() > 30 {
        return Err(JourneyError::Size);
    }
    for s in &j.steps {
        if BundlePath::new(&s.page).is_err() || s.title.len() > 200 {
            return Err(JourneyError::Page(s.page.clone()));
        }
    }
    Ok(())
}

/// Breadth-first walk of navigation links from the entry page.
pub fn infer(bundle: &Bundle, graph: &Graph) -> Result<Journey, JourneyError> {
    let is_html = |p: &&BundlePath| p.extension().starts_with("htm");
    let entry = bundle
        .files
        .keys()
        .filter(is_html)
        .min_by_key(|p| {
            (
                p.file_name() != "index.html",
                p.as_str().matches('/').count(),
                p.as_str().len(),
            )
        })
        .ok_or(JourneyError::NoPage)?;
    let mut seen = BTreeSet::from([entry.clone()]);
    let mut queue = VecDeque::from([entry.clone()]);
    let mut steps = Vec::new();
    while let Some(page) = queue.pop_front() {
        steps.push(Step {
            title: format!("Open {}", page.as_str()),
            page: page.as_str().into(),
        });
        if steps.len() == 30 {
            break;
        }
        for e in graph.edges.get(&page).into_iter().flatten() {
            if e.reference.kind == RefKind::Navigation {
                if let Target::Local { path, .. } = &e.target {
                    if is_html(&path) && seen.insert(path.clone()) {
                        queue.push_back(path.clone());
                    }
                }
            }
        }
    }
    Ok(Journey {
        steps,
        origin: "inferred".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn infers_from_links_and_validates() {
        let mut b = Bundle::default();
        b.files.insert(
            BundlePath::new("index.html").unwrap(),
            b"<a href=two.html>x</a>".to_vec(),
        );
        b.files.insert(
            BundlePath::new("two.html").unwrap(),
            b"<a href=index.html>x</a>".to_vec(),
        );
        let j = infer(&b, &splint_graph::build(&b)).unwrap();
        assert_eq!(j.steps.len(), 2);
        assert_eq!(parse("{\"steps\":[]}"), Err(JourneyError::Size));
        assert!(matches!(
            parse("{\"steps\":[{\"title\":\"t\",\"page\":\"../x\"}]}"),
            Err(JourneyError::Page(_))
        ));
    }
}
