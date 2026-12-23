//! The server's log level: flags, configuration and `RUST_LOG`.

#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::time::Duration;

use assert_cmd::Command;
use predicates::Predicate;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

use crate::common::{command, config_file};

/// Runs the stdio server and returns its stderr. An API key is configured so the server
/// gets past client construction and logs the startup line before the transport starts;
/// stdin is empty, so the transport sees end of input at once and the server exits. A
/// timeout backs this up so a server that kept serving fails the test instead of hanging
/// it. The exit status is not asserted: only the startup log matters.
fn startup_stderr(configure: impl FnOnce(&mut Command)) -> String {
    let config = config_file("");
    let mut command = command();
    command
        .env("NO_COLOR", "1")
        .env("PROWLARR_API_KEY", "test-key")
        .arg("--config")
        .arg(config.path())
        .write_stdin("")
        .timeout(Duration::from_secs(60));
    configure(&mut command);
    let output = command.output().unwrap();
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn unset_log_level_defaults_to_info() {
    let stderr = startup_stderr(|_| {});
    assert!(
        contains("prowlarr-mcp starting").eval(&stderr),
        "stderr: {stderr}"
    );
}

#[test]
fn quiet_flag_silences_startup_line() {
    let stderr = startup_stderr(|command| {
        command.arg("-q");
    });
    assert!(
        contains("prowlarr-mcp starting").not().eval(&stderr),
        "stderr: {stderr}"
    );
}

#[test]
fn an_invalid_configured_level_warns_once_and_falls_back_to_info() {
    let stderr = startup_stderr(|command| {
        command.env("PROWLARR_LOG_LEVEL", "loud");
    });
    assert!(
        contains("prowlarr-mcp starting").eval(&stderr),
        "stderr: {stderr}"
    );
    let warnings: Vec<&str> = stderr
        .lines()
        .filter(|line| line.contains("WARN"))
        .collect();
    assert_eq!(warnings.len(), 1, "stderr: {stderr}");
    assert!(
        warnings[0].contains("PROWLARR_LOG_LEVEL"),
        "{}",
        warnings[0]
    );
    assert!(!warnings[0].contains("loud"), "{}", warnings[0]);
}

#[test]
fn rust_log_overrides_an_invalid_configured_level_without_a_warning() {
    let stderr = startup_stderr(|command| {
        command
            .env("PROWLARR_LOG_LEVEL", "loud")
            .env("RUST_LOG", "prowlarr_mcp=info");
    });
    assert!(
        contains("prowlarr-mcp starting").eval(&stderr),
        "stderr: {stderr}"
    );
    assert!(contains("WARN").not().eval(&stderr), "stderr: {stderr}");
}

#[test]
fn log_level_env_warn_hides_startup_line() {
    let stderr = startup_stderr(|command| {
        command.env("PROWLARR_LOG_LEVEL", "warn");
    });
    assert!(
        contains("prowlarr-mcp starting").not().eval(&stderr),
        "stderr: {stderr}"
    );
}
