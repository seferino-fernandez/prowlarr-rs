//! Response bodies shared by every crate's tests, stored once at the
//! workspace root.

#![expect(
    clippy::panic,
    reason = "a missing or malformed fixture must fail the test that reads it"
)]

use serde_json::Value;

const DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/v1/");

/// The fixture `tests/fixtures/v1/<name>.json`, parsed.
pub(crate) fn fixture(name: &str) -> Value {
    let path = format!("{DIRECTORY}{name}.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}
