//! Anti-corruption boundary for a browser recording (HAR) of the demo while it still worked.
//!
//! The recording holds cookies and tokens, so it never leaves memory. Endpoint cataloguing is
//! done by ruvnet/site-harness's `inventoryCapture`: this crate converts the HAR into that
//! library's capture format and then accepts only responses its inventory lists.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use splint_types::sha256_hex;
use std::collections::BTreeMap;
use url::Url;

pub const MAX_HAR_BYTES: usize = 12 << 20;
const MAX_ENTRIES: usize = 2000;
const MAX_BODY: usize = 1 << 20;

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum RecordingError {
    #[error("the recording is larger than 12 MB")]
    TooLarge,
    #[error("this is not a HAR recording")]
    NotHar,
    #[error("the recording has no usable requests")]
    Empty,
    #[error("the endpoint list does not belong to this recording")]
    Inventory,
}

#[derive(Debug, Clone)]
struct Exchange {
    method: String,
    url: Url,
    status: u16,
    resource_type: String,
    request_headers: BTreeMap<String, String>,
    content_type: String,
    body: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Recording {
    exchanges: Vec<Exchange>,
}

/// What the inventory says about one group of requests.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Endpoint {
    method: String,
    path: String,
    request_ids: Vec<usize>,
    observed_blocked: bool,
    auth: Auth,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Auth {
    observed: bool,
}
#[derive(Debug, Deserialize)]
struct Inventory {
    endpoints: Vec<Endpoint>,
}

/// A recorded response that answers one of the demo's requests.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answer {
    /// The reference text in the demo that this answers.
    pub raw: String,
    /// `GET /path` as the inventory groups it.
    pub endpoint: String,
    /// The request was signed in, so the response may hold private data.
    pub signed_in: bool,
    pub body: String,
}

fn headers(value: &serde_json::Value) -> BTreeMap<String, String> {
    value["headers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| {
            Some((
                h["name"].as_str()?.to_ascii_lowercase(),
                h["value"].as_str()?.to_owned(),
            ))
        })
        .collect()
}

fn exchange(entry: &serde_json::Value) -> Option<Exchange> {
    let request = &entry["request"];
    let response = &entry["response"];
    let url = Url::parse(request["url"].as_str()?).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let content = &response["content"];
    let body = content["text"].as_str().and_then(|t| {
        if content["encoding"].as_str() == Some("base64") {
            String::from_utf8(STANDARD.decode(t).ok()?).ok()
        } else {
            Some(t.to_owned())
        }
    });
    Some(Exchange {
        method: request["method"].as_str()?.to_ascii_uppercase(),
        url,
        status: u16::try_from(response["status"].as_u64()?).ok()?,
        resource_type: entry["_resourceType"]
            .as_str()
            .unwrap_or("fetch")
            .to_owned(),
        request_headers: headers(request),
        content_type: content["mimeType"].as_str().unwrap_or("").to_owned(),
        body: body.filter(|b| b.len() <= MAX_BODY),
    })
}

impl Recording {
    pub fn parse(har: &[u8]) -> Result<Self, RecordingError> {
        if har.len() > MAX_HAR_BYTES {
            return Err(RecordingError::TooLarge);
        }
        let value: serde_json::Value =
            serde_json::from_slice(har).map_err(|_| RecordingError::NotHar)?;
        let entries = value["log"]["entries"]
            .as_array()
            .ok_or(RecordingError::NotHar)?;
        let exchanges: Vec<Exchange> = entries
            .iter()
            .take(MAX_ENTRIES)
            .filter_map(exchange)
            .collect();
        if exchanges.is_empty() {
            return Err(RecordingError::Empty);
        }
        Ok(Self { exchanges })
    }

    /// The capture document `inventoryCapture` reads. Ids are positions in this recording.
    pub fn capture(&self) -> String {
        let exchanges: Vec<_> = self
            .exchanges
            .iter()
            .enumerate()
            .map(|(id, e)| {
                serde_json::json!({
                    "id": id,
                    "resourceType": e.resource_type,
                    "request": { "method": e.method, "url": e.url.as_str(), "headers": e.request_headers },
                    "response": { "status": e.status, "headers": {}, "body": e.body, "contentType": e.content_type },
                })
            })
            .collect();
        serde_json::json!({
            "id": "cdemo", "at": "1970-01-01T00:00:00Z", "url": "", "finalUrl": "",
            "cookies": [], "exchanges": exchanges,
        })
        .to_string()
    }

    /// For each requested reference, the recorded JSON answer the inventory supports.
    /// `wanted` pairs the reference text with the absolute URL it resolves to.
    pub fn answers(
        &self,
        inventory: &str,
        wanted: &[(String, String)],
    ) -> Result<Vec<Answer>, RecordingError> {
        let inventory: Inventory =
            serde_json::from_str(inventory).map_err(|_| RecordingError::Inventory)?;
        let mut out: Vec<Answer> = Vec::new();
        for (raw, address) in wanted {
            let Ok(address) = Url::parse(address) else {
                continue;
            };
            // A relative address has no server of its own: match on path and query alone.
            let relative = address.host_str() == Some("bundle.invalid");
            for endpoint in &inventory.endpoints {
                if endpoint.method != "GET" || endpoint.observed_blocked {
                    continue;
                }
                let mut found = None;
                for &id in &endpoint.request_ids {
                    let e = self.exchanges.get(id).ok_or(RecordingError::Inventory)?;
                    let same_server = relative
                        || (e.url.host_str() == address.host_str()
                            && e.url.port_or_known_default() == address.port_or_known_default());
                    if same_server
                        && e.url.path() == address.path()
                        && e.url.query() == address.query()
                        && (200..300).contains(&e.status)
                    {
                        // The latest recorded answer wins.
                        found = e
                            .body
                            .as_ref()
                            .filter(|b| serde_json::from_str::<serde_json::Value>(b).is_ok())
                            .or(found);
                    }
                }
                if let Some(body) = found {
                    if !out.iter().any(|a| &a.raw == raw) {
                        out.push(Answer {
                            raw: raw.clone(),
                            endpoint: format!("GET {}", endpoint.path),
                            signed_in: endpoint.auth.observed,
                            body: body.clone(),
                        });
                    }
                }
            }
        }
        Ok(out)
    }
}

/// Digest that pins a repair choice to exactly the answer the user saw.
pub fn digest(body: &str) -> String {
    sha256_hex(body.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn har() -> Vec<u8> {
        serde_json::json!({"log": {"entries": [
            {"request": {"method": "GET", "url": "http://localhost:8787/api/a.json", "headers": [{"name": "Cookie", "value": "s=1"}]},
             "response": {"status": 200, "content": {"mimeType": "application/json", "text": "[1]"}}},
            {"request": {"method": "GET", "url": "http://localhost:8787/api/a.json", "headers": []},
             "response": {"status": 500, "content": {"mimeType": "application/json", "text": "[2]"}}},
            {"request": {"method": "GET", "url": "file:///etc/x", "headers": []}, "response": {"status": 200, "content": {}}},
        ]}})
        .to_string()
        .into_bytes()
    }
    fn inventory(ids: &[usize]) -> String {
        serde_json::json!({"endpoints": [{"method": "GET", "path": "/api/a.json", "requestIds": ids,
            "observedBlocked": false, "auth": {"observed": true}}]})
        .to_string()
    }
    fn wanted(url: &str) -> Vec<(String, String)> {
        vec![("r".into(), url.into())]
    }

    #[test]
    fn converts_and_takes_only_successful_answers_the_inventory_lists() {
        let r = Recording::parse(&har()).unwrap();
        assert!(r.capture().contains("\"cookie\":\"s=1\""));
        assert!(!r.capture().contains("file:"));
        for url in [
            "http://localhost:8787/api/a.json",
            "https://bundle.invalid/api/a.json",
        ] {
            let a = r.answers(&inventory(&[0, 1]), &wanted(url)).unwrap();
            assert_eq!((a[0].body.as_str(), a[0].signed_in), ("[1]", true));
        }
        for url in [
            "http://localhost:9999/api/a.json",
            "http://localhost:8787/api/a.json?x=1",
        ] {
            assert!(r
                .answers(&inventory(&[0]), &wanted(url))
                .unwrap()
                .is_empty());
        }
        // Without an inventory entry nothing is recovered.
        assert!(r
            .answers(
                "{\"endpoints\":[]}",
                &wanted("http://localhost:8787/api/a.json")
            )
            .unwrap()
            .is_empty());
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(Recording::parse(b"{}").unwrap_err(), RecordingError::NotHar);
        assert_eq!(
            Recording::parse(b"{\"log\":{\"entries\":[]}}").unwrap_err(),
            RecordingError::Empty
        );
        assert_eq!(
            Recording::parse(&vec![b' '; MAX_HAR_BYTES + 1]).unwrap_err(),
            RecordingError::TooLarge
        );
        let r = Recording::parse(&har()).unwrap();
        let url = wanted("http://localhost:8787/api/a.json");
        assert!(r.answers("nope", &url).is_err());
        assert!(r.answers(&inventory(&[99]), &url).is_err());
    }
}
