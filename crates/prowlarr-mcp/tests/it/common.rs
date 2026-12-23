//! Hermetic `prowlarr-mcp` processes: no inherited environment or host
//! configuration.

#![expect(
    clippy::expect_used,
    reason = "a missing test binary or failed setup must fail the test"
)]

use std::ffi::OsString;
use std::io::Write as _;

use tempfile::NamedTempFile;

/// The coverage tools' profile path, which a child must inherit for its
/// coverage data to be collected; `None` outside a coverage run.
fn profile_file() -> Option<OsString> {
    std::env::var_os("LLVM_PROFILE_FILE")
}

/// The server binary with an empty environment, except the coverage
/// profile path.
pub(crate) fn command() -> assert_cmd::Command {
    let mut command = assert_cmd::Command::cargo_bin("prowlarr-mcp").expect("binary exists");
    command.env_clear();
    if let Some(profile) = profile_file() {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// [`command`] as a [`std::process::Command`], for tests that talk to the
/// server while it runs.
pub(crate) fn spawnable() -> std::process::Command {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin!("prowlarr-mcp"));
    command.env_clear();
    if let Some(profile) = profile_file() {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// A config file holding `contents`, removed when dropped.
pub(crate) fn config_file(contents: &str) -> NamedTempFile {
    let mut file = NamedTempFile::new().expect("temp file");
    file.write_all(contents.as_bytes()).expect("config written");
    file
}
