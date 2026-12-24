//! Verbosity and core request tracing, through the real binary because the
//! subscriber writes to the process's stderr.
//!
//! Prowlarr answers each run's one status request, so a logged run ends in the
//! `request completed` event; one test points at an unreachable Prowlarr for
//! the `request failed` event.

#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::thread::JoinHandle;

use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

use crate::common::{answer_one_request, spawn, unreachable_url};

const API_KEY: &str = "cli-trace-key-4e91d0";

/// Writes a config file so tests do not read the platform default config.
fn config_file(contents: &str) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), contents).unwrap();
    file
}

/// A Prowlarr that answers one status request.
struct Status {
    url: String,
    request: JoinHandle<String>,
}

impl Status {
    fn start() -> Self {
        let (url, request) = answer_one_request(&serde_json::json!({
            "appName": "Prowlarr",
            "instanceName": "Prowlarr Test",
            "version": "2.0.0",
            "osName": "linux",
            "branch": "main"
        }));
        Self { url, request }
    }

    /// `prowlarr` pointed at this Prowlarr with `config`.
    fn command(&self, config: &tempfile::NamedTempFile) -> assert_cmd::Command {
        command_at(&self.url, config)
    }

    /// Checks that the one request was the status route, sent with the key.
    fn assert_requested(self) {
        let head = self.request.join().unwrap().to_ascii_lowercase();
        assert!(head.starts_with("get /api/v1/system/status "), "{head}");
        assert!(
            head.contains(&format!("\r\nx-api-key: {API_KEY}\r\n")),
            "{head}"
        );
    }
}

/// `prowlarr` pointed at `url` with `config`.
fn command_at(url: &str, config: &tempfile::NamedTempFile) -> assert_cmd::Command {
    let mut command = spawn();
    command
        .arg("--config")
        .arg(config.path())
        .args(["--base-url", url, "--api-key", API_KEY]);
    command
}

#[test]
fn debug_verbosity_writes_request_event_without_api_key() {
    let server = Status::start();
    let config = config_file("");

    server
        .command(&config)
        .env("NO_COLOR", "1")
        .args(["-vvv", "status"])
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr(
            contains("request completed")
                .and(contains("method=GET"))
                .and(contains(r#"route="/api/v1/system/status""#))
                .and(contains("status=200"))
                .and(contains("elapsed_ms="))
                .and(contains(API_KEY).not()),
        );
    server.assert_requested();
}

#[test]
fn no_secret_reaches_the_log_at_the_highest_verbosity() {
    const SENT: &str = "cli-sentinel-sent-password";
    const RETURNED: &str = "cli-sentinel-returned-cookie";
    let (url, request) = answer_one_request(&serde_json::json!({
        "id": 7,
        "name": "Tracker",
        "fields": [{"name": "cookie", "privacy": "normal", "value": RETURNED}]
    }));
    let config = config_file("");
    let body = serde_json::json!({
        "id": 7,
        "name": "Tracker",
        "fields": [{"name": "password", "privacy": "password", "value": SENT}]
    });

    command_at(&url, &config)
        .env("NO_COLOR", "1")
        .args(["-vvvv", "--output", "json", "indexers", "update", "7", "-"])
        .write_stdin(body.to_string())
        .assert()
        .success()
        .stdout(contains(RETURNED))
        .stderr(
            contains("request completed")
                .and(contains(API_KEY).not())
                .and(contains(SENT).not())
                .and(contains(RETURNED).not()),
        );
    let head = request.join().unwrap();
    assert!(head.starts_with("PUT /api/v1/indexer/7"), "{head}");
}

#[test]
fn debug_verbosity_writes_the_failed_request_event_without_api_key() {
    let config = config_file("");

    command_at(&unreachable_url(), &config)
        .env("NO_COLOR", "1")
        .args(["-vvv", "status"])
        .assert()
        .code(1)
        .stderr(
            contains("request failed")
                .and(contains("method=GET"))
                .and(contains(r#"route="/api/v1/system/status""#))
                .and(contains("elapsed_ms="))
                .and(contains(API_KEY).not()),
        );
}

#[test]
fn default_verbosity_writes_no_request_events() {
    let server = Status::start();
    let config = config_file("");

    server
        .command(&config)
        .arg("status")
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr(
            contains("request completed")
                .not()
                .and(contains("/api/v1/system/status").not())
                .and(contains(API_KEY).not()),
        );
    server.assert_requested();
}

#[test]
fn log_level_env_writes_request_event_without_verbosity_flag() {
    let server = Status::start();
    let config = config_file("");

    server
        .command(&config)
        .env("NO_COLOR", "1")
        .env("PROWLARR_LOG_LEVEL", "debug")
        .arg("status")
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr(
            contains("request completed")
                .and(contains(r#"route="/api/v1/system/status""#))
                .and(contains(API_KEY).not()),
        );
    server.assert_requested();
}

#[test]
fn config_file_log_level_writes_request_event() {
    let server = Status::start();
    let config = config_file("[log]\nlevel = \"debug\"\n");

    server
        .command(&config)
        .env("NO_COLOR", "1")
        .arg("status")
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr(
            contains("request completed")
                .and(contains(r#"route="/api/v1/system/status""#))
                .and(contains(API_KEY).not()),
        );
    server.assert_requested();
}

#[test]
fn quiet_flag_overrides_log_level_env() {
    let server = Status::start();
    let config = config_file("");

    server
        .command(&config)
        .env("NO_COLOR", "1")
        .env("PROWLARR_LOG_LEVEL", "debug")
        .args(["-q", "status"])
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr(
            contains("request completed")
                .not()
                .and(contains("/api/v1/system/status").not())
                .and(contains(API_KEY).not()),
        );
    server.assert_requested();
}

#[test]
fn explicit_verbosity_overrides_log_level_env_and_config() {
    let quiet_config = config_file("[log]\nlevel = \"error\"\n");
    let debug_config = config_file("[log]\nlevel = \"debug\"\n");

    let verbose_server = Status::start();
    verbose_server
        .command(&quiet_config)
        .env("NO_COLOR", "1")
        .env("PROWLARR_LOG_LEVEL", "error")
        .args(["-vvv", "status"])
        .assert()
        .success()
        .stderr(contains("request completed").and(contains(API_KEY).not()));
    verbose_server.assert_requested();

    let quiet_server = Status::start();
    quiet_server
        .command(&debug_config)
        .env("NO_COLOR", "1")
        .env("PROWLARR_LOG_LEVEL", "debug")
        .args(["-v", "status"])
        .assert()
        .success()
        .stderr(
            contains("request completed")
                .not()
                .and(contains(API_KEY).not()),
        );
    quiet_server.assert_requested();
}

#[test]
fn rust_log_overrides_flags_log_level_env_and_config() {
    let server = Status::start();
    let config = config_file("[log]\nlevel = \"error\"\n");

    server
        .command(&config)
        .env("NO_COLOR", "1")
        .env("RUST_LOG", "prowlarr_core=debug")
        .env("PROWLARR_LOG_LEVEL", "error")
        .args(["-q", "status"])
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr(
            contains("request completed")
                .and(contains(r#"route="/api/v1/system/status""#))
                .and(contains(API_KEY).not()),
        );
    server.assert_requested();
}

#[test]
fn no_log_setting_writes_nothing_to_stderr_on_success() {
    let server = Status::start();
    let config = config_file("");

    server
        .command(&config)
        .arg("status")
        .assert()
        .success()
        .stdout(contains("Prowlarr Test"))
        .stderr("");
    server.assert_requested();
}

#[test]
fn log_lines_have_no_ansi_colour_when_stderr_is_not_a_terminal() {
    let server = Status::start();
    let config = config_file("");

    server
        .command(&config)
        .args(["-vvv", "status"])
        .assert()
        .success()
        .stderr(contains("request completed").and(contains("\x1b[").not()));
    server.assert_requested();
}
