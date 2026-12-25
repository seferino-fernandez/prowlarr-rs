//! The server's own command line: help, completions and man pages.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

use crate::common::{command, spawnable};

#[test]
fn help_lists_verbosity_flags() {
    command().arg("--help").assert().success().stdout(
        contains("MCP server exposing the Prowlarr API")
            .and(contains("--verbose"))
            .and(contains("--quiet")),
    );
}

#[test]
fn completions_generates_static_script() {
    command()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("prowlarr-mcp"));
}

#[test]
fn completions_generates_nushell_script() {
    command()
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern prowlarr-mcp"));
}

#[cfg(target_os = "linux")]
#[test]
fn completions_to_a_full_device_are_an_error() {
    let output = spawnable()
        .args(["completions", "bash"])
        .stdout(
            std::fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .unwrap(),
        )
        .output()
        .unwrap();

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(
        stderr.starts_with("Error: writing the completion script"),
        "{stderr}"
    );
}

#[test]
fn completions_to_a_closed_pipe_are_no_error() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);

    let output = spawnable()
        .args(["completions", "bash"])
        .stdout(writer)
        .output()
        .unwrap();

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{stderr}");
    assert_eq!(stderr, "");
}

#[test]
fn man_generates_pages() {
    let dir = tempfile::tempdir().unwrap();
    command()
        .args(["man", dir.path().to_str().unwrap()])
        .assert()
        .success();
    assert!(dir.path().join("prowlarr-mcp.1").exists());
}

#[test]
fn a_man_page_directory_that_cannot_be_made_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();
    let pages = file.join("man");
    command()
        .args(["man", pages.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(contains(format!(
            "writing man pages to '{}'",
            pages.display()
        )));
}

#[test]
fn dynamic_completion_registration() {
    command()
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(contains("COMPLETE"));
}
