//! Argument values parse into core types, not enums that shadow them.

#![expect(
    clippy::expect_used,
    reason = "an unreadable source must fail the test"
)]

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("source directory is readable") {
        let path = entry.expect("directory entry is readable").path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// The names of the enums that derive or implement `ValueEnum` in `source`.
fn value_enums(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut derived = false;
    for line in source.lines().map(str::trim) {
        if line.starts_with("#[derive(") && line.contains("ValueEnum") {
            derived = true;
        }
        let declared = line.split_once("enum ").filter(|(before, _)| {
            before.is_empty() || before.ends_with("pub ") || before.ends_with(") ")
        });
        if derived && let Some((_, rest)) = declared {
            names.extend(rest.split([' ', '{', '<']).next().map(str::to_owned));
            derived = false;
        }
        if let Some((_, rest)) = line.split_once("ValueEnum for ") {
            names.extend(rest.split([' ', '{', '<']).next().map(str::to_owned));
        }
    }
    names
}

#[test]
fn only_the_output_format_and_completion_shell_are_cli_value_enums() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for name in ["prowlarr-cli", "prowlarr-catalog"] {
        rust_files(&crates.join(name).join("src"), &mut files);
    }
    let mut found = files
        .iter()
        .flat_map(|file| value_enums(&std::fs::read_to_string(file).expect("source is UTF-8")))
        .collect::<Vec<_>>();
    found.sort();

    assert_eq!(found, ["CompletionShell", "OutputFormat"]);
}

#[test]
fn the_scan_finds_derived_and_implemented_value_enums() {
    let source = "
        #[derive(Clone, clap::ValueEnum)]
        pub(crate) enum Derived { A }
        impl clap::ValueEnum for Implemented { }
        #[derive(Clone)]
        enum Plain { B }
    ";

    assert_eq!(value_enums(source), ["Derived", "Implemented"]);
}
