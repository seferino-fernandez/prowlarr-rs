//! The CLI adapter's tests: the command tree matches the catalogue and has no
//! control surface, and argv parses into each operation's parameters.

use std::collections::BTreeSet;

use clap::{Arg, Command, CommandFactory, FromArgMatches, Parser as _};
use prowlarr_catalog::cli::{CliOperation, Outcome};
use prowlarr_catalog::ops::{applications, commands, history, indexers, logs, releases};
use prowlarr_catalog::{Operation, Visitor, visit};
use prowlarr_core::client::AllowedCommand;
use serde_json::json;

use crate::args::Cli;

#[derive(Debug, Default)]
struct CommandInventory {
    all_leaves: Vec<String>,
    hidden_commands: Vec<String>,
    command_aliases: Vec<(String, String)>,
    forbidden_arguments: Vec<String>,
}

fn walk_command(command: &Command) -> CommandInventory {
    let mut inventory = CommandInventory::default();
    visit_command(command, &mut Vec::new(), &mut inventory);
    inventory.all_leaves.sort();
    inventory.hidden_commands.sort();
    inventory.command_aliases.sort();
    inventory.forbidden_arguments.sort();
    inventory
}

fn visit_command(command: &Command, path: &mut Vec<String>, inventory: &mut CommandInventory) {
    let display_path = if path.is_empty() {
        command.get_name().to_string()
    } else {
        path.join(" ")
    };

    if !path.is_empty() && command.is_hide_set() {
        inventory.hidden_commands.push(display_path.clone());
    }
    if !path.is_empty() {
        inventory.command_aliases.extend(
            command
                .get_all_aliases()
                .map(|alias| (display_path.clone(), alias.to_string())),
        );
    }
    for argument in command.get_arguments() {
        for name in argument_names(argument) {
            if is_forbidden_control(&name) {
                inventory
                    .forbidden_arguments
                    .push(format!("{display_path} --{name}"));
            }
        }
    }

    if command.get_subcommands().next().is_none() {
        if !path.is_empty() {
            inventory.all_leaves.push(display_path);
        }
        return;
    }
    for child in command.get_subcommands() {
        path.push(child.get_name().to_string());
        visit_command(child, path, inventory);
        path.pop();
    }
}

fn argument_names(argument: &Arg) -> BTreeSet<String> {
    let mut names = BTreeSet::from([argument.get_id().as_str().to_string()]);
    if let Some(long) = argument.get_long() {
        names.insert(long.to_string());
    }
    if let Some(aliases) = argument.get_all_aliases() {
        names.extend(aliases.into_iter().map(str::to_string));
    }
    if argument.get_short() == Some('y') {
        names.insert("yes".to_string());
    }
    names
}

fn is_forbidden_control(name: &str) -> bool {
    let normalized = name.replace('-', "_").to_ascii_lowercase();
    normalized == "yes"
        || [
            "confirm",
            "approval",
            "token",
            "dry_run",
            "reveal_secret",
            "show_secret",
        ]
        .iter()
        .any(|forbidden| normalized.contains(forbidden))
}

/// The catalogue's CLI paths: group leaves, then shortcuts.
fn catalogue_paths() -> (Vec<String>, Vec<String>) {
    struct Paths(Vec<String>, Vec<String>);
    impl Visitor for Paths {
        fn cli<O: CliOperation>(&mut self) {
            let face = O::SPEC.cli.face().expect("CLI operations have a CLI face");
            self.0.push(format!("{} {}", face.group, face.name));
            if let Some(shortcut) = face.shortcut {
                self.1.push(shortcut.name.to_string());
            }
        }
    }
    let mut paths = Paths(Vec::new(), Vec::new());
    visit(&mut paths);
    (paths.0, paths.1)
}

/// How many catalogue operations declare a CLI face, counted from their specs
/// rather than pinned; the catalogue's own tests pin the total.
fn operations_with_a_cli_face() -> usize {
    struct Count(usize);
    impl Visitor for Count {
        fn operation<O: Operation>(&mut self) {
            self.0 = self
                .0
                .saturating_add(usize::from(O::SPEC.cli.face().is_some()));
        }
    }
    let mut count = Count(0);
    visit(&mut count);
    count.0
}

#[test]
fn command_tree_is_exactly_the_catalogue_and_has_no_control_surface() {
    let inventory = walk_command(&Cli::command());
    let (mut leaves, shortcuts) = catalogue_paths();
    assert_eq!(leaves.len(), operations_with_a_cli_face());
    assert_eq!(shortcuts, ["status"]);

    leaves.extend(shortcuts);
    leaves.extend(["completions".to_string(), "man".to_string()]);
    leaves.sort();
    assert_eq!(inventory.all_leaves, leaves);
    assert_eq!(inventory.hidden_commands, [] as [String; 0]);
    assert_eq!(inventory.command_aliases, [] as [(String, String); 0]);
    // The one global `--yes` answers the destructive-command prompt; no
    // command adds its own confirmation or dry-run switch.
    assert_eq!(inventory.forbidden_arguments, ["prowlarr --yes"]);
    let yes = Cli::command()
        .get_arguments()
        .find(|argument| argument.get_long() == Some("yes"))
        .map(|argument| (argument.get_short(), argument.is_global_set()));
    assert_eq!(yes, Some((Some('y'), true)));
}

#[test]
fn leaves_are_plural_nouns_with_standard_verbs_and_settings_live_under_settings() {
    let leaves = walk_command(&Cli::command()).all_leaves;

    for expected in [
        "tasks list",
        "tasks get",
        "backups list",
        "updates list",
        "health-checks list",
        "settings get",
        "tag-details list",
        "tag-details get",
        "log-files list",
        "log-files get",
        "indexers bulk-edit",
        "applications bulk-edit",
        "download-clients bulk-edit",
        "releases bulk-grab",
        "system status",
        "status",
    ] {
        assert!(
            leaves.iter().any(|leaf| leaf == expected),
            "{expected}: {leaves:?}"
        );
    }
    for leaf in &leaves {
        for retired in [
            "system task",
            "system backups",
            "system updates",
            "system health",
            "host-config",
            "list-details",
            "get-details",
            "logs file",
            "bulk-update",
            "grab-bulk",
        ] {
            assert!(
                !leaf.starts_with(retired) && !leaf.ends_with(retired),
                "{leaf}"
            );
        }
        assert!(!leaf.starts_with("config "), "{leaf}");
    }
}

#[test]
fn settings_get_takes_the_section_as_a_positional() {
    Cli::try_parse_from(["prowlarr", "settings", "get", "host"]).expect("host is a section");
    assert!(Cli::try_parse_from(["prowlarr", "settings", "get"]).is_err());
    assert!(Cli::try_parse_from(["prowlarr", "settings", "get", "ui"]).is_err());
}

#[test]
fn every_catalogue_operation_with_a_cli_face_is_registered() {
    struct Count {
        operations: usize,
        cli: usize,
    }
    impl Visitor for Count {
        fn operation<O: Operation>(&mut self) {
            self.operations += usize::from(O::SPEC.cli.face().is_some());
        }
        fn cli<O: CliOperation>(&mut self) {
            self.cli += 1;
        }
    }
    let mut count = Count {
        operations: 0,
        cli: 0,
    };
    visit(&mut count);
    assert_eq!(count.operations, count.cli);
}

#[test]
fn mutating_command_groups_describe_themselves_as_managed() {
    let cli = Cli::command();

    for name in [
        "indexers",
        "applications",
        "download-clients",
        "notifications",
    ] {
        let about = cli
            .find_subcommand(name)
            .and_then(Command::get_about)
            .map_or_default(ToString::to_string);
        assert!(about.starts_with("Manage"), "{name}: {about}");
        assert!(!about.contains("Read"), "{name}: {about}");
    }
}

#[test]
fn metadata_walk_includes_hidden_commands_aliases_and_every_node_argument() {
    let command = Command::new("synthetic")
        .arg(Arg::new("root_safe").long("safe"))
        .subcommand(
            Command::new("visible")
                .alias("visible-alias")
                .arg(Arg::new("confirmation").long("confirmation")),
        )
        .subcommand(
            Command::new("hidden")
                .hide(true)
                .subcommand(Command::new("leaf").arg(Arg::new("token").long("token"))),
        );

    let inventory = walk_command(&command);

    assert_eq!(inventory.all_leaves, ["hidden leaf", "visible"]);
    assert_eq!(inventory.hidden_commands, ["hidden"]);
    assert_eq!(
        inventory.command_aliases,
        [("visible".to_string(), "visible-alias".to_string())]
    );
    assert_eq!(
        inventory.forbidden_arguments,
        ["hidden leaf --token", "visible --confirmation"]
    );
}

/// Parses `argv` with the real command tree and returns the arguments of the
/// leaf `O` is registered at.
fn args<O: CliOperation>(argv: &[&str]) -> O::Args {
    let matches = Cli::command()
        .try_get_matches_from(argv)
        .unwrap_or_else(|error| panic!("{argv:?} parses: {error}"));
    let face = O::SPEC.cli.face().expect("CLI face");
    let leaf = matches
        .subcommand_matches(face.group)
        .and_then(|group| group.subcommand_matches(face.name))
        .unwrap_or_else(|| panic!("{argv:?} selects {} {}", face.group, face.name));
    O::Args::from_arg_matches(leaf).expect("leaf arguments parse")
}

/// The parameters `argv` gives operation `O`, in their debug form.
fn params<O: CliOperation>(argv: &[&str]) -> String
where
    O::Params: std::fmt::Debug,
{
    let params = O::params(&args::<O>(argv), &mut std::io::empty())
        .unwrap_or_else(|_| panic!("{argv:?} converts"));
    format!("{params:?}")
}

#[test]
fn every_curated_command_parses_into_its_own_invocation() {
    struct Paths(Vec<(&'static str, &'static str, &'static str)>);
    impl Visitor for Paths {
        fn cli<O: CliOperation>(&mut self) {
            let face = O::SPEC.cli.face().expect("CLI face");
            let argv = match face.name {
                "get" | "delete" => "7",
                _ => "",
            };
            self.0.push((face.group, face.name, argv));
        }
    }
    let mut paths = Paths(Vec::new());
    visit(&mut paths);
    for (group, leaf, id) in paths.0 {
        let mut argv = vec!["prowlarr", group, leaf];
        if !id.is_empty() {
            argv.push(id);
        }
        let Ok(cli) = Cli::try_parse_from(&argv) else {
            continue; // Required arguments; covered by the per-family tests.
        };
        let crate::args::Command::Operation(invocation) = cli.command else {
            panic!("{argv:?} is a curated command");
        };
        assert_eq!(invocation.path(), (group, leaf), "{argv:?}");
    }
    let cli = Cli::try_parse_from(["prowlarr", "status"]).expect("status parses");
    let crate::args::Command::Operation(invocation) = cli.command else {
        panic!("status is a curated command");
    };
    assert_eq!(invocation.path(), ("system", "status"));
}

#[test]
fn release_search_parses_defaults_repeated_filters_and_bounds() {
    let parsed = args::<releases::Search>(&[
        "prowlarr",
        "releases",
        "search",
        "--query",
        "ubuntu",
        "--type",
        "search",
        "--indexer-id",
        "7",
        "--indexer-id",
        "8",
        "--category-id",
        "2000",
        "--category-id",
        "5000",
    ]);
    assert_eq!(parsed.query.as_deref(), Some("ubuntu"));
    assert_eq!(
        parsed.search_type,
        Some(prowlarr_core::models::SearchType::Search)
    );
    assert_eq!(
        parsed
            .indexer_ids
            .iter()
            .map(|id| id.get())
            .collect::<Vec<_>>(),
        vec![7, 8]
    );
    assert_eq!(
        parsed
            .category_ids
            .iter()
            .map(|id| id.get())
            .collect::<Vec<_>>(),
        vec![2000, 5000]
    );
    assert_eq!(parsed.limit.get(), 50);
    assert_eq!(parsed.offset.get(), 0);

    let expected = format!(
        "{:?}",
        prowlarr_core::SearchQuery::default()
            .limit(prowlarr_core::models::SearchLimit::new_const::<50>())
            .offset(prowlarr_core::models::Offset::new_const::<3>())
            .query("ubuntu")
            .search_type(prowlarr_core::models::SearchType::Search)
            .indexer(prowlarr_core::models::IndexerId::new(7).expect("positive"))
            .indexer(prowlarr_core::models::IndexerId::new(8).expect("positive"))
            .category(prowlarr_core::models::CategoryId::new(2000).expect("positive"))
            .category(prowlarr_core::models::CategoryId::new(5000).expect("positive"))
    );
    assert_eq!(
        params::<releases::Search>(&[
            "prowlarr",
            "releases",
            "search",
            "--query",
            "ubuntu",
            "--type",
            "search",
            "--indexer-id",
            "7",
            "--indexer-id",
            "8",
            "--category-id",
            "2000",
            "--category-id",
            "5000",
            "--offset",
            "3",
        ]),
        expected
    );
}

#[test]
fn release_search_rejects_invalid_ids_and_out_of_range_bounds() {
    Cli::try_parse_from(["prowlarr", "releases", "search", "--category-id", "0"])
        .expect("0 is the Other category");
    for invalid in [
        vec!["prowlarr", "releases", "search", "--indexer-id", "0"],
        vec!["prowlarr", "releases", "search", "--category-id=-1"],
        vec!["prowlarr", "releases", "search", "--limit", "1001"],
        vec!["prowlarr", "releases", "search", "--limit", "-1"],
        vec!["prowlarr", "releases", "search", "--offset", "-1"],
    ] {
        assert!(Cli::try_parse_from(invalid).is_err());
    }
}

#[test]
fn release_grab_commands_require_complete_body_sources() {
    Cli::try_parse_from(["prowlarr", "releases", "grab", "-"]).expect("single grab accepts stdin");
    Cli::try_parse_from(["prowlarr", "releases", "bulk-grab", "releases.json"])
        .expect("bulk grab accepts a file");
    assert!(Cli::try_parse_from(["prowlarr", "releases", "grab"]).is_err());
    assert!(Cli::try_parse_from(["prowlarr", "releases", "bulk-grab"]).is_err());
}

#[test]
fn indexers_command_tree_parses_all_six_reads_and_validates_ids_and_protocols() {
    for command in [
        vec!["prowlarr", "indexers", "list"],
        vec!["prowlarr", "indexers", "get", "7"],
        vec!["prowlarr", "indexers", "schema"],
        vec!["prowlarr", "indexers", "status"],
        vec!["prowlarr", "indexers", "categories"],
        vec![
            "prowlarr",
            "indexers",
            "stats",
            "--start",
            "2026-07-01T00:00:00Z",
            "--end",
            "2026-07-17T12:30:00Z",
            "--indexer-id",
            "8",
            "--indexer-id",
            "7",
            "--protocol",
            "torrent",
            "--protocol",
            "usenet",
            "--tag-id",
            "5",
            "--tag-id",
            "3",
        ],
    ] {
        Cli::try_parse_from(command).expect("approved indexer read command parses");
    }

    for invalid in [
        vec!["prowlarr", "indexers", "get", "0"],
        vec!["prowlarr", "indexers", "get", "-1"],
        vec!["prowlarr", "indexers", "stats", "--indexer-id", "0"],
        vec!["prowlarr", "indexers", "stats", "--tag-id", "-1"],
        vec!["prowlarr", "indexers", "stats", "--protocol", "Usenet"],
    ] {
        assert!(Cli::try_parse_from(invalid).is_err());
    }
}

#[test]
fn indexer_stats_and_triage_arguments_become_ordered_queries() {
    let stats = params::<indexers::Stats>(&[
        "prowlarr",
        "indexers",
        "stats",
        "--start",
        "2026-07-01T00:00:00Z",
        "--end",
        "2026-07-17T12:30:00Z",
        "--indexer-id",
        "8",
        "--indexer-id",
        "7",
        "--protocol",
        "torrent",
        "--protocol",
        "usenet",
        "--tag-id",
        "5",
        "--tag-id",
        "3",
    ]);
    let expected = prowlarr_core::IndexerStatisticsQuery::default()
        .start_date("2026-07-01T00:00:00Z".parse().expect("timestamp"))
        .end_date("2026-07-17T12:30:00Z".parse().expect("timestamp"))
        .indexer(prowlarr_core::models::IndexerId::new(8).expect("positive"))
        .indexer(prowlarr_core::models::IndexerId::new(7).expect("positive"))
        .protocol(prowlarr_core::models::DownloadProtocol::Torrent)
        .protocol(prowlarr_core::models::DownloadProtocol::Usenet)
        .tag(prowlarr_core::models::TagId::new(5).expect("positive"))
        .tag(prowlarr_core::models::TagId::new(3).expect("positive"));
    assert_eq!(stats, format!("{expected:?}"));

    let triage = args::<indexers::Triage>(&["prowlarr", "indexers", "triage"]);
    assert_eq!(
        triage.history_limit.get(),
        prowlarr_core::IndexerTriageQuery::DEFAULT_HISTORY_LIMIT.get()
    );
    assert!(
        Cli::try_parse_from(["prowlarr", "indexers", "triage", "--history-limit", "51"]).is_err()
    );
}

/// Every provider family parses the same write commands and rejects
/// non-positive mutation ids; `bulk` families also take the bulk verbs.
fn provider_writes_parse(group: &str, id: &str, action: &str, bulk: bool) {
    let mut commands = vec![
        vec!["prowlarr", group, "create", "body.json"],
        vec!["prowlarr", group, "create", "body.json", "--force-save"],
        vec!["prowlarr", group, "update", id, "body.json"],
        vec!["prowlarr", group, "update", id, "body.json", "--force-save"],
        vec!["prowlarr", group, "delete", id],
        vec!["prowlarr", group, "test", "body.json"],
        vec!["prowlarr", group, "test", "body.json", "--force-test"],
        vec!["prowlarr", group, "test-all"],
        vec!["prowlarr", group, "action", action, "body.json"],
    ];
    if bulk {
        commands.push(vec!["prowlarr", group, "bulk-edit", "body.json"]);
        commands.push(vec!["prowlarr", group, "bulk-delete", "body.json"]);
    }
    for command in commands {
        Cli::try_parse_from(&command).unwrap_or_else(|error| panic!("{command:?}: {error}"));
    }
    let mut invalid = vec![
        vec!["prowlarr", group, "update", "0", "body.json"],
        vec!["prowlarr", group, "update", "-1", "body.json"],
        vec!["prowlarr", group, "delete", "0"],
        vec!["prowlarr", group, "delete", "-1"],
        vec!["prowlarr", group, "get", "0"],
        vec!["prowlarr", group, "get", "-1"],
    ];
    if !bulk {
        invalid.push(vec!["prowlarr", group, "bulk-edit", "body.json"]);
        invalid.push(vec!["prowlarr", group, "bulk-delete", "body.json"]);
    }
    for command in invalid {
        assert!(Cli::try_parse_from(&command).is_err(), "{command:?}");
    }
    for read in ["list", "schema"] {
        Cli::try_parse_from(["prowlarr", group, read]).expect("provider read parses");
    }
    Cli::try_parse_from(["prowlarr", group, "get", id]).expect("provider get parses");
}

#[test]
fn provider_command_trees_parse_every_write_and_validate_mutation_ids() {
    provider_writes_parse("indexers", "7", "refreshSettings", true);
    provider_writes_parse("indexer-proxies", "7", "check", false);
    provider_writes_parse("applications", "7", "sync", true);
    provider_writes_parse("download-clients", "4", "getCategories", true);
    provider_writes_parse("notifications", "4", "getDevices", false);
}

#[test]
fn app_profiles_command_tree_parses_all_six_operations_and_validates_ids() {
    for command in [
        vec!["prowlarr", "app-profiles", "list"],
        vec!["prowlarr", "app-profiles", "get", "7"],
        vec!["prowlarr", "app-profiles", "create", "body.json"],
        vec!["prowlarr", "app-profiles", "update", "7", "body.json"],
        vec!["prowlarr", "app-profiles", "delete", "7"],
        vec!["prowlarr", "app-profiles", "schema"],
    ] {
        Cli::try_parse_from(command).expect("approved app-profile command parses");
    }

    for invalid in [
        vec!["prowlarr", "app-profiles", "get", "0"],
        vec!["prowlarr", "app-profiles", "get", "-1"],
        vec!["prowlarr", "app-profiles", "update", "0", "body.json"],
        vec!["prowlarr", "app-profiles", "update", "-1", "body.json"],
        vec!["prowlarr", "app-profiles", "delete", "0"],
        vec!["prowlarr", "app-profiles", "delete", "-1"],
    ] {
        assert!(Cli::try_parse_from(invalid).is_err());
    }
}

#[test]
fn sync_check_waits_only_with_sync_and_classifies_its_outcome() {
    assert_eq!(
        params::<applications::SyncCheck>(&["prowlarr", "applications", "sync-check"]),
        format!(
            "{:?}",
            prowlarr_core::ApplicationSyncCheckOptions::default()
        )
    );
    let synced = args::<applications::SyncCheck>(&[
        "prowlarr",
        "applications",
        "sync-check",
        "--sync",
        "--force-sync",
        "--timeout",
        "9",
    ]);
    let options =
        applications::SyncCheck::params(&synced, &mut std::io::empty()).expect("converts");
    let request = options.sync.expect("a sync is requested");
    assert!(request.force_sync);
    assert_eq!(request.wait.timeout(), std::time::Duration::from_secs(9));
    assert_eq!(
        request.wait.poll_interval(),
        std::time::Duration::from_secs(1)
    );
    assert!(
        Cli::try_parse_from(["prowlarr", "applications", "sync-check", "--force-sync"]).is_err()
    );
    let sync = |force_sync, seconds| prowlarr_core::ApplicationSyncCheckOptions {
        sync: Some(prowlarr_core::client::ApplicationSyncRequest {
            force_sync,
            wait: prowlarr_core::CommandWaitOptions::new(
                std::time::Duration::from_secs(1),
                std::time::Duration::from_secs(seconds),
            )
            .unwrap(),
        }),
    };
    for (argv, expected) in [
        (&["--sync", "--force-sync"][..], sync(true, 300)),
        (&["--sync"][..], sync(false, 300)),
        (&["--sync", "--timeout", "1"][..], sync(false, 1)),
    ] {
        let mut full = vec!["prowlarr", "applications", "sync-check"];
        full.extend(argv);
        assert_eq!(
            applications::SyncCheck::params(
                &args::<applications::SyncCheck>(&full),
                &mut std::io::empty()
            )
            .expect("converts"),
            expected,
            "{full:?}"
        );
    }

    let invalid = json!({"applications": [{"test": {"isValid": false}}], "sync": null});
    assert_eq!(
        applications::SyncCheck::outcome(&synced, &invalid),
        Outcome::Failed("application validation failed".to_string())
    );
    let untested = json!({"applications": [{"test": null}], "sync": null});
    assert_eq!(
        applications::SyncCheck::outcome(&synced, &untested),
        Outcome::Success
    );
    let running = json!({"applications": [], "sync": {"id": 5, "status": "started"}});
    assert_eq!(
        applications::SyncCheck::outcome(&synced, &running),
        Outcome::Pending(
            "application indexer sync still started after 9s; check with prowlarr commands get 5"
                .to_string()
        )
    );
}

#[test]
fn command_run_waits_only_when_asked_and_rejects_misplaced_force_sync() {
    let queued = args::<commands::Run>(&["prowlarr", "commands", "run", "backup"]);
    let backup = commands::Run::params(&queued, &mut std::io::empty()).expect("converts");
    assert_eq!(backup.command, AllowedCommand::Backup);
    assert_eq!(backup.wait, None);
    for (command, expected) in [
        (
            json!({"id": 3, "status": "queued"}),
            Outcome::Pending("queued; check with prowlarr commands get 3".to_string()),
        ),
        (
            json!({"id": 3}),
            Outcome::Pending("no status; check with prowlarr commands get 3".to_string()),
        ),
        (json!({"id": 3, "status": "completed"}), Outcome::Success),
        (
            json!({"id": 3, "status": "failed"}),
            Outcome::Failed("command failed".to_string()),
        ),
    ] {
        assert_eq!(
            commands::Run::outcome(&queued, &command),
            expected,
            "{command}"
        );
    }
    assert_eq!(commands::Run::check(&queued), Ok(()));

    let waited = args::<commands::Run>(&[
        "prowlarr",
        "commands",
        "run",
        "application-indexer-sync",
        "--force-sync",
        "--wait",
        "--timeout",
        "30",
    ]);
    let run = commands::Run::params(&waited, &mut std::io::empty()).expect("converts");
    assert_eq!(
        run.command,
        AllowedCommand::ApplicationIndexerSync { force_sync: true }
    );
    assert_eq!(
        run.wait.map(prowlarr_core::CommandWaitOptions::timeout),
        Some(std::time::Duration::from_secs(30))
    );
    assert_eq!(
        commands::Run::outcome(
            &waited,
            &json!({"id": 3, "status": "failed", "message": "boom"})
        ),
        Outcome::Failed("command failed: boom".to_string())
    );

    let misplaced =
        args::<commands::Run>(&["prowlarr", "commands", "run", "backup", "--force-sync"]);
    assert_eq!(
        commands::Run::check(&misplaced),
        Err("--force-sync applies only to application-indexer-sync, not backup".to_string())
    );
}

#[test]
fn command_run_maps_each_command_and_its_wait_flags() {
    let seconds = |seconds| {
        Some(
            prowlarr_core::CommandWaitOptions::new(
                std::time::Duration::from_secs(1),
                std::time::Duration::from_secs(seconds),
            )
            .unwrap(),
        )
    };
    for (argv, command, wait) in [
        (
            &["application-indexer-sync", "--force-sync"][..],
            AllowedCommand::ApplicationIndexerSync { force_sync: true },
            None,
        ),
        (
            &["application-indexer-sync"][..],
            AllowedCommand::ApplicationIndexerSync { force_sync: false },
            None,
        ),
        (
            &["check-health", "--wait"][..],
            AllowedCommand::CheckHealth,
            seconds(300),
        ),
        (
            &["backup", "--wait"][..],
            AllowedCommand::Backup,
            seconds(300),
        ),
        (
            &["backup", "--wait", "--timeout", "5"][..],
            AllowedCommand::Backup,
            seconds(5),
        ),
        (
            &["indexer-definition-update", "--wait", "--timeout", "1"][..],
            AllowedCommand::IndexerDefinitionUpdate,
            seconds(1),
        ),
        (
            &["clean-up-history"][..],
            AllowedCommand::CleanUpHistory,
            None,
        ),
    ] {
        let mut full = vec!["prowlarr", "commands", "run"];
        full.extend(argv);
        let parsed = args::<commands::Run>(&full);
        assert_eq!(commands::Run::check(&parsed), Ok(()), "{full:?}");
        assert_eq!(
            commands::Run::params(&parsed, &mut std::io::empty()).expect("converts"),
            commands::RunCommand { command, wait },
            "{full:?}"
        );
    }
}

#[test]
fn history_and_log_filters_become_ordered_queries() {
    let history = params::<history::List>(&[
        "prowlarr",
        "history",
        "list",
        "--page",
        "2",
        "--event-type",
        "releaseGrabbed",
        "--indexer-id",
        "4",
        "--successful",
        "true",
    ]);
    let expected = prowlarr_core::HistoryQuery::default()
        .page(prowlarr_core::models::Page::new_const::<2>())
        .page_size(prowlarr_core::models::PageSize::new_const::<50>())
        .event_type(prowlarr_core::models::HistoryEventFilter::ReleaseGrabbed)
        .successful(true)
        .indexer(prowlarr_core::models::IndexerId::new(4).expect("positive"));
    assert_eq!(history, format!("{expected:?}"));

    let indexer = args::<history::Indexer>(&["prowlarr", "history", "indexer", "4"]);
    assert_eq!(indexer.limit.get(), 50);

    let descending = params::<logs::List>(&[
        "prowlarr",
        "logs",
        "list",
        "--sort-direction",
        "descending",
        "--level",
        "warn",
    ]);
    let expected_descending = prowlarr_core::LogQuery::default()
        .page_size(prowlarr_core::models::PageSize::new_const::<50>())
        .sort_direction(prowlarr_core::models::SortDirection::Descending)
        .level(prowlarr_core::LogLevel::Warn);
    assert_eq!(descending, format!("{expected_descending:?}"));

    let paged = params::<logs::List>(&[
        "prowlarr",
        "logs",
        "list",
        "--page",
        "2",
        "--page-size",
        "5",
        "--sort-direction",
        "ascending",
        "--level",
        "error",
    ]);
    let expected_paged = prowlarr_core::LogQuery::default()
        .page(prowlarr_core::models::Page::new_const::<2>())
        .page_size(prowlarr_core::models::PageSize::new_const::<5>())
        .sort_direction(prowlarr_core::models::SortDirection::Ascending)
        .level(prowlarr_core::LogLevel::Error);
    assert_eq!(paged, format!("{expected_paged:?}"));
    assert_eq!(
        params::<logs::List>(&["prowlarr", "logs", "list"]),
        format!(
            "{:?}",
            prowlarr_core::LogQuery::default()
                .page_size(prowlarr_core::models::PageSize::new_const::<50>())
        )
    );

    for filename in ["prowlarr.txt", "prowlarr.0.txt"] {
        let file = args::<logs::File>(&["prowlarr", "log-files", "get", filename]);
        assert_eq!(
            logs::File::params(&file, &mut std::io::empty()).expect("converts"),
            prowlarr_core::LogFileName::new(filename).expect("valid name")
        );
    }
}

/// A file holding `value` as JSON, and its path.
fn body_file(value: &serde_json::Value) -> tempfile::NamedTempFile {
    let mut file = tempfile::NamedTempFile::new().expect("body file");
    serde_json::to_writer(&mut file, value).expect("write body");
    std::io::Write::flush(&mut file).expect("flush body");
    file
}

fn file_path(file: &tempfile::NamedTempFile) -> &str {
    file.path().to_str().expect("UTF-8 path")
}

/// The JSON a parsed body sends: equal to the file's JSON when nothing was
/// dropped, added or changed on the way in.
fn sent(body: &impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(body).expect("body serializes")
}

/// Provider create, update, test and action read the complete body file into
/// their parameters unchanged, and map each force flag, id and action name;
/// the HTTP contract of those parameters is the catalogue's.
fn provider_bodies_and_flags_become_params<K: prowlarr_catalog::ops::providers::Family>(
    group: &str,
) {
    use prowlarr_catalog::ops::providers::{Action, Create, Test, Update};

    let body = json!({
        "name": "Alpha",
        "implementation": "Shared",
        "configContract": "SharedSettings",
        "tags": [3, 5],
        "futureProviderSetting": {"mode": "strict", "retries": 2}
    });
    let file = body_file(&body);
    let source = file_path(&file);
    for (flag, expected) in [(None, "No"), (Some("--force-save"), "Yes")] {
        let mut create_argv = vec!["prowlarr", group, "create", source];
        create_argv.extend(flag);
        let (created, create_force) =
            Create::<K>::params(&args::<Create<K>>(&create_argv), &mut std::io::empty())
                .expect("create params");
        assert_eq!(sent(&created), body, "{create_argv:?}");
        assert_eq!(format!("{create_force:?}"), expected, "{create_argv:?}");

        let mut update_argv = vec!["prowlarr", group, "update", "17", source];
        update_argv.extend(flag);
        let (id, updated, update_force) =
            Update::<K>::params(&args::<Update<K>>(&update_argv), &mut std::io::empty())
                .expect("update params");
        assert_eq!(K::id_value(id), 17, "{update_argv:?}");
        assert_eq!(sent(&updated), body, "{update_argv:?}");
        assert_eq!(format!("{update_force:?}"), expected, "{update_argv:?}");
    }
    for (flag, expected) in [(None, "No"), (Some("--force-test"), "Yes")] {
        let mut test_argv = vec!["prowlarr", group, "test", source];
        test_argv.extend(flag);
        let (tested, test_force) =
            Test::<K>::params(&args::<Test<K>>(&test_argv), &mut std::io::empty())
                .expect("test params");
        assert_eq!(sent(&tested), body, "{test_argv:?}");
        assert_eq!(format!("{test_force:?}"), expected, "{test_argv:?}");
    }
    let action_argv = ["prowlarr", group, "action", "exactName", source];
    let (name, acted) =
        Action::<K>::params(&args::<Action<K>>(&action_argv), &mut std::io::empty())
            .expect("action params");
    assert_eq!(name, "exactName");
    assert_eq!(sent(&acted), body, "{action_argv:?}");
}

/// Bulk update and bulk delete read their complete body files unchanged.
fn bulk_bodies_become_params<K: prowlarr_catalog::ops::providers::BulkFamily>(group: &str) {
    use prowlarr_catalog::ops::providers::{BulkDelete, BulkUpdate};

    let update = json!({"ids": [8, 6], "tags": [3, 5], "applyTags": "replace"});
    let update_file = body_file(&update);
    let update_argv = ["prowlarr", group, "bulk-edit", file_path(&update_file)];
    let updated =
        BulkUpdate::<K>::params(&args::<BulkUpdate<K>>(&update_argv), &mut std::io::empty())
            .expect("bulk params");
    assert_eq!(sent(&updated), update, "{update_argv:?}");

    let delete = json!({"ids": [8, 6]});
    let delete_file = body_file(&delete);
    let delete_argv = ["prowlarr", group, "bulk-delete", file_path(&delete_file)];
    let deleted =
        BulkDelete::<K>::params(&args::<BulkDelete<K>>(&delete_argv), &mut std::io::empty())
            .expect("bulk params");
    assert_eq!(sent(&deleted), delete, "{delete_argv:?}");
}

#[test]
fn provider_body_files_and_force_flags_become_params() {
    use prowlarr_core::models::{Application, DownloadClient, Indexer, IndexerProxy, Notification};
    provider_bodies_and_flags_become_params::<Indexer>("indexers");
    provider_bodies_and_flags_become_params::<IndexerProxy>("indexer-proxies");
    provider_bodies_and_flags_become_params::<Application>("applications");
    provider_bodies_and_flags_become_params::<DownloadClient>("download-clients");
    provider_bodies_and_flags_become_params::<Notification>("notifications");
    bulk_bodies_become_params::<Indexer>("indexers");
    bulk_bodies_become_params::<Application>("applications");
    bulk_bodies_become_params::<DownloadClient>("download-clients");
}

#[test]
fn app_profile_body_files_become_params_with_independent_ids() {
    use prowlarr_catalog::ops::app_profiles::{Create, Update};

    let profile = |name: &str| {
        json!({
            "id": 41,
            "name": name,
            "enableRss": true,
            "enableAutomaticSearch": false,
            "enableInteractiveSearch": true,
            "minimumSeeders": 6
        })
    };
    let create = profile("Create input");
    let create_file = body_file(&create);
    let create_argv = [
        "prowlarr",
        "app-profiles",
        "create",
        file_path(&create_file),
    ];
    let created = Create::params(&args::<Create>(&create_argv), &mut std::io::empty())
        .expect("create params");
    assert_eq!(sent(&created), create);

    let update = profile("Update input");
    let update_file = body_file(&update);
    let update_argv = [
        "prowlarr",
        "app-profiles",
        "update",
        "17",
        file_path(&update_file),
    ];
    let (id, updated) = Update::params(&args::<Update>(&update_argv), &mut std::io::empty())
        .expect("update params");
    assert_eq!(
        id.get(),
        17,
        "the route id is the argument, not the body's 41"
    );
    assert_eq!(sent(&updated), update);
}

#[test]
fn release_grab_body_files_become_params() {
    let release = |guid: &str| {
        json!({
            "guid": guid,
            "title": "Ubuntu 26.04 amd64",
            "indexerId": 7,
            "size": 1024,
            "protocol": "usenet",
            "downloadUrl": "https://indexer.invalid/download?apikey=sentinel-release-api-key&release=ubuntu"
        })
    };
    let single = release("single-input");
    let single_file = body_file(&single);
    let single_argv = ["prowlarr", "releases", "grab", file_path(&single_file)];
    let grabbed =
        releases::Grab::params(&args::<releases::Grab>(&single_argv), &mut std::io::empty())
            .expect("grab params");
    assert_eq!(sent(&grabbed), single);

    let bulk = json!([release("bulk-first"), release("bulk-second")]);
    let bulk_file = body_file(&bulk);
    let bulk_argv = ["prowlarr", "releases", "bulk-grab", file_path(&bulk_file)];
    let grabbed_bulk = releases::GrabBulk::params(
        &args::<releases::GrabBulk>(&bulk_argv),
        &mut std::io::empty(),
    )
    .expect("grab params");
    assert_eq!(sent(&grabbed_bulk), bulk);
}
