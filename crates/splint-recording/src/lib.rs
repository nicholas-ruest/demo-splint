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
const MAX_ENTRIES: usize = 5000;
pub const REDACTION: &str = "REDACTED-BY-DEMO-SPLINT";
const MAX_BODY: usize = 1 << 20;

#[derive(Debug, PartialEq, thiserror::Error)]
pub enum RecordingError {
    #[error("the recording is larger than 12 MB")]
    TooLarge,
    #[error("this is not a HAR recording")]
    NotHar,
    #[error("the recording holds more than 5000 requests; record only the demo")]
    TooMany,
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
    /// Cookie, authorization and key values the recording itself carried.
    credentials: Vec<String>,
}

/// What the inventory says about one group of requests.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Endpoint {
    method: String,
    path: String,
    request_ids: Vec<usize>,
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
    /// `GET server/path`, with the path as the inventory groups it.
    pub endpoint: String,
    /// The request was signed in, so the response may hold private data.
    pub signed_in: bool,
    pub body: String,
    /// Values removed because the recording used them to sign in.
    pub scrubbed: usize,
    /// The ZIP's own copy of this data, if it has one, to compare shapes.
    pub local: Option<String>,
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

/// Shorter values are too likely to be ordinary words or numbers.
const MIN_CREDENTIAL: usize = 8;

/// Whether a cookie or header of this name signs a request in.
fn signs_in(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "auth", "token", "session", "sid", "jwt", "csrf", "api-key", "apikey", "secret",
    ]
    .iter()
    .any(|k| name.contains(k))
}

/// Long mixed letters and digits: an identifier nobody types, whatever the cookie is called.
fn opaque(value: &str) -> bool {
    value.len() >= 16
        && value.bytes().any(|b| b.is_ascii_digit())
        && value.bytes().any(|b| b.is_ascii_alphabetic())
}

fn credentials(entry: &serde_json::Value) -> Vec<String> {
    let mut out = Vec::new();
    let mut cookie = |pair: &str| {
        if let Some((name, value)) = pair.split_once('=') {
            let value = value.trim();
            if signs_in(name.trim()) || opaque(value) {
                out.push(value.to_owned());
            }
        }
    };
    let mut others = Vec::new();
    for side in ["request", "response"] {
        for (name, value) in headers(&entry[side]) {
            match name.as_str() {
                "cookie" => value.split(';').for_each(&mut cookie),
                "set-cookie" => value
                    .lines()
                    .filter_map(|l| l.split(';').next())
                    .for_each(&mut cookie),
                _ if signs_in(&name) => {
                    others.extend(value.split_whitespace().last().map(str::to_owned));
                }
                _ => {}
            }
        }
    }
    out.extend(others);
    out.retain(|v| v.len() >= MIN_CREDENTIAL);
    out
}

/// Remove credentials from the text values and names inside a JSON document, so it stays valid.
fn scrub(value: &mut serde_json::Value, secrets: &[String]) -> usize {
    use serde_json::Value;
    match value {
        Value::String(text) => {
            let mut found = 0;
            for secret in secrets {
                let n = text.matches(secret.as_str()).count();
                if n > 0 {
                    found += n;
                    *text = text.replace(secret.as_str(), REDACTION);
                }
            }
            found
        }
        Value::Array(items) => items.iter_mut().map(|v| scrub(v, secrets)).sum(),
        Value::Object(map) => map.values_mut().map(|v| scrub(v, secrets)).sum(),
        _ => 0,
    }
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
        if entries.len() > MAX_ENTRIES {
            return Err(RecordingError::TooMany);
        }
        let exchanges: Vec<Exchange> = entries.iter().filter_map(exchange).collect();
        if exchanges.is_empty() {
            return Err(RecordingError::Empty);
        }
        let mut credentials: Vec<String> = entries.iter().flat_map(credentials).collect();
        // Longest first, so one value inside another is not left half visible.
        credentials.sort_by_key(|v| (std::cmp::Reverse(v.len()), v.clone()));
        credentials.dedup();
        Ok(Self {
            exchanges,
            credentials,
        })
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
            // Answers from two different servers cannot be told apart by a relative address.
            let mut servers = std::collections::BTreeSet::new();
            let mut found: Option<(usize, String, &Endpoint, &String)> = None;
            for endpoint in &inventory.endpoints {
                if endpoint.method != "GET" {
                    continue;
                }
                for &id in &endpoint.request_ids {
                    let e = self.exchanges.get(id).ok_or(RecordingError::Inventory)?;
                    let same_server = relative
                        || (e.url.host_str() == address.host_str()
                            && e.url.port_or_known_default() == address.port_or_known_default());
                    let json = e
                        .body
                        .as_ref()
                        .filter(|b| serde_json::from_str::<serde_json::Value>(b).is_ok());
                    if let Some(body) = json.filter(|_| {
                        same_server
                            && e.url.path() == address.path()
                            && e.url.query() == address.query()
                            && (200..300).contains(&e.status)
                    }) {
                        let server = e.url.origin().ascii_serialization();
                        servers.insert(server.clone());
                        // The latest recorded answer wins.
                        if found.as_ref().is_none_or(|(at, ..)| *at < id) {
                            found = Some((id, server, endpoint, body));
                        }
                    }
                }
            }
            if let (1, Some((_, server, endpoint, body))) = (servers.len(), found) {
                if !out.iter().any(|a| &a.raw == raw) {
                    let mut parsed: serde_json::Value =
                        serde_json::from_str(body).map_err(|_| RecordingError::NotHar)?;
                    let scrubbed = scrub(&mut parsed, &self.credentials);
                    // An untouched answer keeps its exact text.
                    let body = if scrubbed == 0 {
                        body.clone()
                    } else {
                        parsed.to_string()
                    };
                    out.push(Answer {
                        raw: raw.clone(),
                        endpoint: format!("GET {server}{}", endpoint.path),
                        signed_in: endpoint.auth.observed,
                        body,
                        scrubbed,
                        local: None,
                    });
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
            "auth": {"observed": true}}]})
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
    fn scrubs_the_recording_s_own_credentials_and_refuses_two_servers() {
        let entry = |host: &str| {
            serde_json::json!({"request": {"method": "GET", "url": format!("http://{host}/a"),
                "headers": [{"name": "Cookie", "value": "sid=9f8e7d6c; view=London-berths; uid=10485760"}, {"name": "Authorization", "value": "Bearer abcdef123"}, {"name": "X-Session-Id", "value": "zz11yy22"}]},
                "response": {"status": 200, "content": {"text": "{\"a\":\"9f8e7d6c\",\"b\":\"abcdef123\",\"c\":\"zz11yy22\",\"town\":\"London-berths\",\"bytes\":10485760}"}}})
        };
        let har = |entries: Vec<serde_json::Value>| {
            Recording::parse(
                &serde_json::json!({"log": {"entries": entries}})
                    .to_string()
                    .into_bytes(),
            )
            .unwrap()
        };
        let url = wanted("https://bundle.invalid/a");
        let one = har(vec![entry("x.test")]);
        let a = one.answers(&inventory(&[0]), &url).unwrap();
        assert_eq!(a[0].scrubbed, 3);
        assert!(a[0].body.contains("London-berths") && a[0].body.contains("10485760"));
        assert!(
            !a[0].body.contains("zz11yy22")
                && !a[0].body.contains("9f8e7d6c")
                && !a[0].body.contains("abcdef123")
        );
        assert_eq!(a[0].endpoint, "GET http://x.test/api/a.json");
        let two = har(vec![entry("x.test"), entry("y.test")]);
        assert!(two.answers(&inventory(&[0, 1]), &url).unwrap().is_empty());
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
