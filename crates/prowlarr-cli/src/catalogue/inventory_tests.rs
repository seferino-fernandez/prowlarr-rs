//! The CLI half of the tool inventory snapshot: the snapshot's CLI paths are
//! exactly the leaves of the clap command tree, and each leaf is served by
//! exactly one MCP tool or deliberately left out of MCP.

use std::collections::BTreeSet;
use std::path::Path;

use clap::{Command, CommandFactory};
use prowlarr_catalog::{Exposure, Operation, Visitor, visit};

use crate::args::Cli;

/// The default-mode inventory snapshot the prowlarr-mcp test
/// `tool_inventory_in_default_mode` checks.
fn snapshot_path() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../prowlarr-mcp/src/tools/schema/snapshots/",
        "prowlarr_mcp__tools__schema__inventory_tests__tool_inventory_default.snap"
    ))
}

/// Every `group leaf` path of the command tree; top-level commands such as
/// `status`, `completions` and `man` are not catalogue group leaves.
fn group_leaves(command: &Command) -> Vec<String> {
    let mut leaves = Vec::new();
    for group in command.get_subcommands() {
        for leaf in group.get_subcommands() {
            assert!(
                leaf.get_subcommands().next().is_none(),
                "{} {} nests deeper than a group leaf",
                group.get_name(),
                leaf.get_name()
            );
            leaves.push(format!("{} {}", group.get_name(), leaf.get_name()));
        }
    }
    leaves
}

/// One catalogue operation as the inventory sees it.
struct Entry {
    id: &'static str,
    cli: Option<String>,
    mcp: Exposure<prowlarr_catalog::McpFace>,
}

fn catalogue() -> Vec<Entry> {
    #[derive(Default)]
    struct Entries(Vec<Entry>);
    impl Visitor for Entries {
        fn operation<O: Operation>(&mut self) {
            self.0.push(Entry {
                id: O::SPEC.id,
                cli: O::SPEC
                    .cli
                    .face()
                    .map(|cli| format!("{} {}", cli.group, cli.name)),
                mcp: O::SPEC.mcp,
            });
        }
    }
    let mut entries = Entries::default();
    visit(&mut entries);
    entries.0
}

/// The MCP tools serving the operation `id`: its own tool, and every tool
/// that covers it.
fn serving_tools(catalogue: &[Entry], id: &str) -> Vec<&'static str> {
    catalogue
        .iter()
        .filter_map(|entry| entry.mcp.face().map(|mcp| (entry.id, mcp)))
        .filter(|(own, mcp)| *own == id || mcp.covers.contains(&id))
        .map(|(_, mcp)| mcp.name)
        .collect()
}

/// The `(tool, cli path)` pairs the snapshot records, one per CLI path of a
/// merged tool's `cli` line.
fn snapshot_pairs(snapshot: &str) -> BTreeSet<(String, String)> {
    snapshot
        .split("\n\n")
        .filter_map(|entry| {
            let field = |key: &str| {
                entry
                    .lines()
                    .find_map(|line| line.strip_prefix(key)?.strip_prefix(": "))
                    .map(str::to_string)
            };
            Some((field("tool")?, field("cli")?))
        })
        .flat_map(|(tool, cli)| {
            cli.split(", ")
                .map(|path| (tool.clone(), path.to_string()))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Every CLI leaf is served by exactly one MCP tool, its own or a merged tool
/// covering it, or is deliberately left out of MCP with a reason that names
/// no tool.
#[test]
fn every_cli_leaf_is_served_by_exactly_one_tool_or_deliberately_hidden() {
    let catalogue = catalogue();
    for leaf in group_leaves(&Cli::command()) {
        let entry = catalogue
            .iter()
            .find(|entry| entry.cli.as_deref() == Some(leaf.as_str()))
            .unwrap_or_else(|| panic!("{leaf} runs no catalogue operation"));
        let tools = serving_tools(&catalogue, entry.id);
        match (tools.as_slice(), entry.mcp) {
            ([_tool], _) => {}
            ([], Exposure::Hidden { reason }) => assert!(
                !reason.trim().is_empty() && !reason.contains("prowlarr_"),
                "{leaf}: an MCP-hidden reason must explain itself without naming a tool: {reason}"
            ),
            (tools, _) => panic!("{leaf} is served by {tools:?}, not exactly one tool"),
        }
    }
}

/// Checks the `cli` line of every entry in the tool inventory snapshot
/// against the clap command tree: each group leaf, paired with the MCP tool
/// serving it, is exactly one snapshot pair.
#[test]
fn tool_inventory_cli_paths_match_the_command_tree() {
    let catalogue = catalogue();
    let mut generated = BTreeSet::new();
    for leaf in group_leaves(&Cli::command()) {
        let tool = catalogue
            .iter()
            .find(|entry| entry.cli.as_deref() == Some(leaf.as_str()))
            .and_then(|entry| serving_tools(&catalogue, entry.id).first().copied())
            .unwrap_or("absent");
        generated.insert((tool.to_string(), leaf));
    }
    generated.extend(
        catalogue
            .iter()
            .filter(|entry| {
                entry.cli.is_none() && entry.mcp.face().is_some_and(|mcp| mcp.covers.is_empty())
            })
            .filter_map(|entry| entry.mcp.face())
            .map(|mcp| (mcp.name.to_string(), "absent".to_string())),
    );

    let committed = snapshot_pairs(
        &std::fs::read_to_string(snapshot_path()).expect("read the tool inventory snapshot"),
    );
    let only_committed = committed.difference(&generated).collect::<Vec<_>>();
    let only_generated = generated.difference(&committed).collect::<Vec<_>>();
    assert!(
        only_committed.is_empty() && only_generated.is_empty(),
        "the command tree differs from {} as (tool, cli path):\n- committed only: {only_committed:#?}\n+ command tree only: {only_generated:#?}\n\
         If the change is intended, accept the new snapshot with `cargo insta review`.",
        snapshot_path().display()
    );
}
