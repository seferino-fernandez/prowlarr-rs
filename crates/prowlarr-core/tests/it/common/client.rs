//! Builds clients for the integration tests and reads what they sent.

use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Config, ProwlarrClient, SecretString};

/// The API key every test client sends.
pub(crate) const API_KEY: &str = "test-key";

/// A client whose requests `server` answers from memory.
#[expect(
    clippy::expect_used,
    reason = "the fixed test key always builds a client"
)]
pub(crate) fn client_for(server: &InMemory) -> ProwlarrClient {
    ProwlarrClient::builder()
        .api_key(SecretString::from(API_KEY))
        .transport(server.clone())
        .build()
        .expect("an in-memory client builds")
}

/// A client that sends its requests over HTTP to `base_url`.
pub(crate) fn client_for_server(base_url: &str) -> prowlarr_core::Result<ProwlarrClient> {
    ProwlarrClient::from_config(&Config {
        base_url: base_url.parse().map_err(prowlarr_core::Error::Config)?,
        api_key: Some(SecretString::from(API_KEY)),
        ..Config::default()
    })
}

/// The JSON body `request` sent, or `None` when it sent no JSON body.
#[expect(
    clippy::expect_used,
    reason = "the client only sends JSON it serialized"
)]
pub(crate) fn json_body(request: &PreparedRequest) -> Option<serde_json::Value> {
    let PreparedBody::Json(bytes) = &request.body else {
        return None;
    };
    Some(serde_json::from_slice(bytes).expect("a JSON body is valid JSON"))
}

/// The query pairs `request` sent, borrowed for comparison with literals.
pub(crate) fn query(request: &PreparedRequest) -> Vec<(&str, &str)> {
    request
        .query
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect()
}

/// What the `Display` output of `api`, which ends up in logs, says after the
/// status.
#[expect(clippy::expect_used, reason = "the format is fixed")]
pub(crate) fn logged(api: &prowlarr_core::error::ApiError) -> String {
    let prefix = format!("API error ({}): ", api.status());
    api.to_string()
        .strip_prefix(&prefix)
        .expect("the status comes first")
        .to_string()
}
