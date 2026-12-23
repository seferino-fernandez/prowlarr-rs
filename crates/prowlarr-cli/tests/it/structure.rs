//! The shape of the command tree: its leaves, their help and clap's own
//! consistency checks.

use std::collections::BTreeSet;

use crate::common::cli;

/// The approved leaf commands, one space-separated path per line, sorted.
const APPROVED: &str = include_str!("leaves.txt");

/// Every leaf command's path below `prowlarr`, such as `indexers list`.
pub(crate) fn leaves() -> BTreeSet<String> {
    fn walk(command: &clap::Command, path: &str, leaves: &mut BTreeSet<String>) {
        for sub in command.get_subcommands() {
            let path = if path.is_empty() {
                sub.get_name().to_owned()
            } else {
                format!("{path} {}", sub.get_name())
            };
            if sub.has_subcommands() {
                walk(sub, &path, leaves);
            } else {
                leaves.insert(path);
            }
        }
    }
    let mut leaves = BTreeSet::new();
    walk(&prowlarr_cli::command(), "", &mut leaves);
    leaves
}

#[test]
fn the_leaf_commands_are_the_approved_set() {
    let approved: BTreeSet<String> = APPROVED.lines().map(str::to_owned).collect();
    let actual = leaves();

    let missing: Vec<_> = approved.difference(&actual).collect();
    let unapproved: Vec<_> = actual.difference(&approved).collect();
    assert!(
        missing.is_empty() && unapproved.is_empty(),
        "leaves.txt lists commands the CLI lacks: {missing:?}; \
         the CLI has commands leaves.txt does not list: {unapproved:?}"
    );
    let lines: Vec<_> = APPROVED.lines().collect();
    assert!(lines.is_sorted(), "leaves.txt is not sorted");
}

#[test]
fn every_leaf_renders_its_help() {
    for leaf in leaves() {
        let path: Vec<&str> = leaf.split(' ').collect();
        let run = cli().args(&path).arg("--help").assert();

        let usage = format!("Usage: prowlarr {leaf}");
        assert!(run.out.contains(&usage), "{leaf}: {}", run.out);
        assert_eq!(run.err, "", "{leaf}");
        run.success();
    }
}

#[test]
fn the_command_tree_passes_clap_debug_assertions() {
    prowlarr_cli::command().debug_assert();
}
