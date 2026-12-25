//! Configuration errors are reported at load, before any client is built.
//!
//! The MCP server's configuration tests pin the same message text for the same
//! inputs, so both binaries report a configuration error the same way.

#![expect(clippy::unwrap_used, reason = "test setup and assertions fail loudly")]

use std::io::Write;

use crate::common::{answer_one_request, spawn};

/// Runs `prowlarr status` with only `envs` set and `config` as the config file,
/// returning its exit code and stderr.
fn run(config: &str, envs: &[(&str, &str)], args: &[&str]) -> (Option<i32>, String) {
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(config.as_bytes()).unwrap();
    let mut command = spawn();
    command
        .env("NO_COLOR", "1")
        .arg("--config")
        .arg(file.path())
        .args(args)
        .arg("status");
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn malformed_timeout_env_fails_with_a_typed_error() {
    let (code, stderr) = run(
        "api_key = \"test-key\"\n",
        &[("PROWLARR_HTTP_TIMEOUT_SECS", "3O")],
        &[],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr: configuration error: invalid PROWLARR_HTTP_TIMEOUT_SECS: \
         expected a whole number of seconds, 1 or more\n"
    );
}

#[test]
fn base_url_with_user_info_in_the_file_fails_at_load_without_echoing_it() {
    let (code, stderr) = run(
        "base_url = \"http://sentinel-user:sentinel-pass@127.0.0.1:9\"\napi_key = \"test-key\"\n",
        &[],
        &[],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr: configuration error: base URL must not contain username or password userinfo\n"
    );
}

#[test]
fn non_http_base_url_flag_fails_before_any_request() {
    let (code, stderr) = run(
        "api_key = \"test-key\"\n",
        &[],
        &["--base-url", "ftp://127.0.0.1:9"],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr: configuration error: base URL must be an HTTP(S) URL that can host API routes\n"
    );
}

#[test]
fn whitespace_only_api_key_in_the_file_fails_with_a_typed_error() {
    let (code, stderr) = run("api_key = \"   \"\n", &[], &[]);
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr: configuration error: API key must not be empty\n"
    );
}

#[test]
fn no_api_key_configured_fails_with_the_setup_hint() {
    let (code, stderr) = run("", &[], &[]);
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr: no API key configured; set PROWLARR_API_KEY, PROWLARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml\n"
    );
}

#[test]
fn flags_win_without_opening_or_parsing_lower_layers() {
    let (url, request) = answer_one_request(&serde_json::json!({}));
    let mut file = tempfile::NamedTempFile::new().unwrap();
    file.write_all(b"api_key = \"from-toml\"\napi_key_file = \"/nonexistent/toml-key\"\n")
        .unwrap();
    let output = spawn()
        .env("NO_COLOR", "1")
        .env("PROWLARR_API_KEY_FILE", "/nonexistent/env-key")
        .env("PROWLARR_BASE_URL", "not a url")
        .arg("--config")
        .arg(file.path())
        .args(["--api-key", "K", "--base-url", &url, "status"])
        .output()
        .unwrap();

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let head = request.join().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("get /api/v1/system/status "), "{head}");
    assert!(head.contains("\r\nx-api-key: k\r\n"), "{head}");
}

#[test]
fn an_invalid_configured_log_level_warns_once_and_the_command_runs() {
    let (url, request) = answer_one_request(&serde_json::json!({}));
    let (code, stderr) = run(
        "",
        &[("PROWLARR_LOG_LEVEL", "loud")],
        &["--base-url", &url, "--api-key", "k"],
    );

    assert_eq!(code, Some(0), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr: warning: invalid log level in PROWLARR_LOG_LEVEL or [log] level; using error\n"
    );
    let head = request.join().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("get /api/v1/system/status "), "{head}");
}
