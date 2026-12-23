//! The tool inventory snapshots: every MCP tool a client sees, with the CLI
//! paths it serves, in the default and the read-only mode.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use prowlarr_catalog::{Visitor, visit};
use prowlarr_core::testing::InMemory;
use serde_json::Value;

use crate::tools::handler::AppTools;
use crate::tools::test_support::{Client, list_tools, read_only_tools, tools_for};

/// A hint as the snapshot records it; an absent hint is kept distinct from
/// `false`.
fn hint(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "true",
        Some(false) => "false",
        None => "absent",
    }
}

/// The sorted strings of a JSON array, or `absent`.
fn list(value: Option<Vec<String>>) -> String {
    value.map_or_else(
        || "absent".to_string(),
        |mut items| {
            items.sort();
            format!("[{}]", items.join(", "))
        },
    )
}

/// The CLI paths each MCP tool serves, keyed by tool name: its own operation's
/// path, or the paths of the operations it covers, in catalogue order. Also
/// the CLI paths of operations no MCP tool serves.
fn catalogue_cli_paths() -> (BTreeMap<&'static str, String>, Vec<String>) {
    struct Entry {
        id: &'static str,
        cli: Option<String>,
        tool: Option<(&'static str, &'static [&'static str])>,
    }
    #[derive(Default)]
    struct Entries(Vec<Entry>);
    impl Visitor for Entries {
        fn operation<O: prowlarr_catalog::Operation>(&mut self) {
            self.0.push(Entry {
                id: O::SPEC.id,
                cli: O::SPEC
                    .cli
                    .face()
                    .map(|cli| format!("{} {}", cli.group, cli.name)),
                tool: O::SPEC.mcp.face().map(|mcp| (mcp.name, mcp.covers)),
            });
        }
    }
    let mut operations = Entries::default();
    visit(&mut operations);
    let operations = operations.0;
    let covered = |id: &str| {
        operations.iter().any(|operation| {
            operation
                .tool
                .is_some_and(|(_, covers)| covers.contains(&id))
        })
    };
    let (mut paths, mut unserved) = (BTreeMap::new(), Vec::new());
    for operation in &operations {
        match operation.tool {
            Some((name, covers)) => {
                let served = operations
                    .iter()
                    .filter(|other| other.id == operation.id || covers.contains(&other.id))
                    .filter_map(|other| other.cli.clone())
                    .collect::<Vec<_>>();
                let cli = if served.is_empty() {
                    "absent".to_string()
                } else {
                    served.join(", ")
                };
                paths.insert(name, cli);
            }
            None if covered(operation.id) => {}
            None => unserved.push(operation.cli.clone().unwrap_or_else(|| "absent".into())),
        }
    }
    (paths, unserved)
}

/// The inventory as a client sees it: each tool `tools/list` advertises with
/// its title, annotations and input properties, and the catalogue CLI paths
/// it serves, then the CLI paths no tool serves.
async fn inventory(tools: &AppTools) -> String {
    let (cli_paths, cli_only) = catalogue_cli_paths();
    let mut entries = Vec::new();
    for tool in list_tools(tools, Client::Legacy).await {
        let name = tool.name.to_string();
        let annotations = tool.annotations.clone().unwrap_or_default();
        let input = Value::Object((*tool.input_schema).clone());
        let properties = input
            .get("properties")
            .and_then(Value::as_object)
            .map(|properties| properties.keys().cloned().collect());
        let required = input
            .get("required")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .map(|item| item.as_str().unwrap_or("<non-string>").to_string())
                    .collect()
            });
        let mut entry = String::new();
        writeln!(entry, "tool: {name}").unwrap();
        writeln!(
            entry,
            "cli: {}",
            cli_paths
                .get(name.as_str())
                .map_or("absent", String::as_str)
        )
        .unwrap();
        writeln!(
            entry,
            "title: {}",
            annotations.title.as_deref().unwrap_or("absent")
        )
        .unwrap();
        writeln!(entry, "read_only: {}", hint(annotations.read_only_hint)).unwrap();
        writeln!(entry, "destructive: {}", hint(annotations.destructive_hint)).unwrap();
        writeln!(entry, "idempotent: {}", hint(annotations.idempotent_hint)).unwrap();
        writeln!(entry, "open_world: {}", hint(annotations.open_world_hint)).unwrap();
        writeln!(entry, "properties: {}", list(properties)).unwrap();
        writeln!(entry, "required: {}", list(required)).unwrap();
        entries.push(entry);
    }
    for cli in cli_only {
        entries.push(format!("tool: absent\ncli: {cli}\n"));
    }
    entries.sort();
    entries.join("\n")
}

/// Pins every tool's CLI paths, name and title, the four annotation hints (an
/// absent hint is kept distinct from `false`), and the input property names
/// and `required` list. The prowlarr-cli test
/// `tool_inventory_cli_paths_match_the_command_tree` reads the default
/// snapshot's CLI paths and checks them against the clap command tree.
#[tokio::test]
async fn tool_inventory_in_default_mode() {
    let tools = tools_for(&InMemory::new());
    insta::assert_snapshot!("tool_inventory_default", inventory(&tools).await);
}

/// Read-only mode advertises only the read-only tools.
#[tokio::test]
async fn tool_inventory_in_read_only_mode() {
    let tools = read_only_tools(&InMemory::new());
    insta::assert_snapshot!("tool_inventory_read_only", inventory(&tools).await);
}
