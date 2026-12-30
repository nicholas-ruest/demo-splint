//! Versioned save/restore. Invariant: a session only restores onto the exact bytes it was made from.
use serde::{Deserialize, Serialize};
use splint_decisions::Event;
use splint_journey::Journey;

pub const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub version: u32,
    pub source_sha256: String,
    pub journey: Journey,
    pub events: Vec<Event>,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SessionError {
    #[error("saved session is unreadable")]
    Unreadable,
    #[error("unsupported session version {0}")]
    Version(u32),
    #[error("saved session belongs to a different bundle")]
    OtherBundle,
}

pub fn encode(saved: &Saved) -> Result<String, SessionError> {
    serde_json::to_string(saved).map_err(|_| SessionError::Unreadable)
}

pub fn decode(json: &str, source_sha256: &str) -> Result<Saved, SessionError> {
    if json.len() > 1 << 20 {
        return Err(SessionError::Unreadable);
    }
    let s: Saved = serde_json::from_str(json).map_err(|_| SessionError::Unreadable)?;
    if s.version != VERSION {
        return Err(SessionError::Version(s.version));
    }
    if s.source_sha256 != source_sha256 {
        return Err(SessionError::OtherBundle);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_foreign_and_future_sessions() {
        let s = Saved {
            version: 1,
            source_sha256: "a".into(),
            journey: Journey {
                steps: vec![],
                origin: String::new(),
            },
            events: vec![],
        };
        let j = encode(&s).unwrap();
        assert_eq!(decode(&j, "a").unwrap(), s);
        assert_eq!(decode(&j, "b"), Err(SessionError::OtherBundle));
        assert_eq!(
            decode(&j.replace("\"version\":1", "\"version\":9"), "a"),
            Err(SessionError::Version(9))
        );
        assert_eq!(decode("{", "a"), Err(SessionError::Unreadable));
    }
}
