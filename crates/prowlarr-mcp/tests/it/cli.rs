//! The server's own command line: help, completions and man pages.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

use crate::common::command;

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
