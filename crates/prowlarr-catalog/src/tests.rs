//! The generated inventory: invariants over every catalogue entry.

use std::collections::BTreeSet;

use crate::{Operation, Policy, Spec, Visitor, visit};

/// Every entry's spec, in [`visit`] order.
fn specs() -> Vec<Spec> {
    struct Specs(Vec<Spec>);
    impl Visitor for Specs {
        fn operation<O: Operation>(&mut self) {
            self.0.push(O::SPEC);
        }
    }
    let mut specs = Specs(Vec::new());
    visit(&mut specs);
    specs.0
}

/// The one deliberate pin of the operation count; every other test derives
/// the count from the catalogue. The MCP tool inventory snapshots pin the
/// operations themselves.
#[test]
fn the_catalogue_has_99_operations_with_unique_snake_case_ids_and_titles() {
    let specs = specs();
    assert_eq!(specs.len(), 99);

    let mut ids = BTreeSet::new();
    for spec in &specs {
        assert!(ids.insert(spec.id), "duplicate id {}", spec.id);
        assert!(
            !spec.id.is_empty() && spec.id.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{} is not snake_case",
            spec.id
        );
        assert!(!spec.title.trim().is_empty(), "{}", spec.id);
        assert!(
            spec.title.starts_with(|c: char| c.is_ascii_uppercase()),
            "{}: titles are sentence case",
            spec.id
        );
    }
}

/// The safety classes every policy must fall into, independent of names.
#[test]
fn policies_fall_into_the_safety_classes() {
    for spec in specs() {
        let id = spec.id;
        let policy = spec.policy;
        if policy.read_only {
            assert_eq!(
                policy.destructive,
                Some(false),
                "{id}: reads set the destructive hint to false"
            );
            assert!(policy.idempotent, "{id}: reads are idempotent");
        } else {
            assert!(
                policy.destructive.is_some(),
                "{id}: writes declare destructiveness"
            );
        }
    }
}

#[test]
fn risky_operations_have_the_policy_of_their_kind() {
    for spec in specs() {
        let id = spec.id;
        let policy = spec.policy;
        if id == "app_profiles_delete" {
            assert_eq!(policy, Policy::DELETE, "{id}");
        } else if id.ends_with("_delete") {
            // Prowlarr removes a deleted indexer from its applications.
            assert_eq!(policy, Policy::EXTERNAL_DELETE, "{id}");
        }
        if id.ends_with("_bulk_edit") {
            assert!(policy.open_world, "{id}: applications receive the edit");
        }
        if matches!(id, "system_restart" | "system_shutdown") {
            assert_eq!(policy, Policy::PROCESS_ACTION, "{id}");
        }
        if id == "commands_run" {
            assert_eq!(
                policy.destructive,
                Some(true),
                "{id}: commands may destroy data"
            );
        }
    }
}

#[test]
fn exactly_the_destructive_presets_need_confirmation() {
    let destructive = [
        Policy::DELETE,
        Policy::EXTERNAL_DELETE,
        Policy::DESTRUCTIVE_EXTERNAL_ACTION,
        Policy::PROCESS_ACTION,
    ];
    let mut confirmed = 0_usize;
    for spec in specs() {
        let expected = destructive.contains(&spec.policy);
        assert_eq!(spec.policy.needs_confirmation(), expected, "{}", spec.id);
        confirmed += usize::from(expected);
    }
    assert!(confirmed > 0, "the catalogue has destructive operations");
}

#[cfg(feature = "cli")]
mod cli {
    use std::collections::BTreeSet;

    use super::specs;
    use crate::{Exposure, GROUPS};

    #[test]
    fn cli_paths_are_unique_named_after_the_id_and_in_known_groups() {
        let mut paths = BTreeSet::new();
        for spec in specs() {
            let cli = match spec.cli {
                Exposure::Exposed(cli) => cli,
                Exposure::Hidden { reason } => {
                    assert!(!reason.trim().is_empty(), "{}", spec.id);
                    continue;
                }
            };
            assert!(
                paths.insert((cli.group, cli.name)),
                "duplicate CLI path {} {}",
                cli.group,
                cli.name
            );
            assert_eq!(
                spec.id,
                format!("{}_{}", cli.group, cli.name).replace('-', "_"),
                "the id names the CLI path"
            );
            assert!(
                GROUPS.iter().any(|group| group.name == cli.group),
                "unknown group {}",
                cli.group
            );
            assert!(!cli.about.get().trim().is_empty(), "{}", spec.id);
        }
        for group in GROUPS {
            assert!(
                paths.iter().any(|(name, _)| *name == group.name),
                "group {} has no operation",
                group.name
            );
        }
    }

    #[test]
    fn groups_list_their_operations_contiguously_in_group_order() {
        let mut seen: Vec<&str> = Vec::new();
        for spec in specs() {
            let Some(cli) = spec.cli.face() else {
                continue;
            };
            if seen.last() != Some(&cli.group) {
                assert!(!seen.contains(&cli.group), "{} is split", cli.group);
                seen.push(cli.group);
            }
        }
        let expected = GROUPS.iter().map(|group| group.name).collect::<Vec<_>>();
        assert_eq!(seen, expected);
    }
}

#[cfg(feature = "mcp")]
mod mcp {
    use std::collections::BTreeSet;

    use super::specs;
    use crate::Exposure;

    #[test]
    fn tool_names_are_unique_and_described() {
        let mut tools = BTreeSet::new();
        for spec in specs() {
            let mcp = match spec.mcp {
                Exposure::Exposed(mcp) => mcp,
                Exposure::Hidden { reason } => {
                    assert!(!reason.trim().is_empty(), "{}", spec.id);
                    continue;
                }
            };
            assert!(tools.insert(mcp.name), "duplicate tool {}", mcp.name);
            assert!(mcp.name.starts_with("prowlarr_"), "{}", mcp.name);
            assert!(!mcp.description.get().trim().is_empty(), "{}", mcp.name);
        }
    }

    /// A tool may cover other operations only where it merges them along the
    /// noun axis or pages a list the CLI prints whole: each covered operation
    /// exists, is hidden from MCP, has the tool's safety policy, and is covered
    /// by exactly one tool.
    #[test]
    fn covered_operations_are_hidden_share_the_policy_and_are_covered_once() {
        let specs = specs();
        let mut covered = BTreeSet::new();
        for spec in &specs {
            let Some(mcp) = spec.mcp.face() else {
                continue;
            };
            for id in mcp.covers {
                let target = specs
                    .iter()
                    .find(|other| other.id == *id)
                    .unwrap_or_else(|| panic!("{} covers unknown {id}", mcp.name));
                assert!(target.mcp.face().is_none(), "{id} is also its own tool");
                assert_eq!(target.policy, spec.policy, "{} covers {id}", mcp.name);
                assert!(covered.insert(*id), "{id} is covered twice");
            }
        }
        assert!(covered.remove("history_since"), "read a page at a time");
        assert_eq!(covered.len(), 51, "the per-family provider operations");
    }

    #[test]
    fn kind_keyed_tools_name_their_kinds_and_where_a_create_starts() {
        let kinds = [
            "indexer",
            "indexer_proxy",
            "application",
            "download_client",
            "notification",
        ];
        let mut merged = 0_usize;
        for spec in specs() {
            let Some(mcp) = spec
                .mcp
                .face()
                .filter(|mcp| !mcp.covers.is_empty() && spec.id.starts_with("providers_"))
            else {
                continue;
            };
            merged += 1;
            let description = mcp.description.get();
            let bulk = mcp.covers.len() == 3;
            for kind in kinds {
                let named = description.contains(&format!("`{kind}`"));
                let expected = !bulk || !matches!(kind, "indexer_proxy" | "notification");
                assert_eq!(named, expected, "{} naming {kind}", mcp.name);
            }
            assert!(
                description.contains("`prowlarr_get_provider_schema`"),
                "{}",
                mcp.name
            );
        }
        assert_eq!(merged, 11);
    }
}
