//! Help text.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;

use crate::common::{cli, spawn};

#[test]
fn help_describes_indexers_and_applications_as_managed() {
    cli().arg("--help").assert().success().stdout(
        contains("Prowlarr from the terminal")
            .and(contains(
                "Manage configured indexers, schemas, tests, and statistics",
            ))
            .and(contains("Manage configured downstream applications"))
            .and(contains("Read configured indexers").not())
            .and(contains("Read configured downstream applications").not()),
    );
}

#[test]
fn no_args_prints_short_help_to_stderr_and_exits_2() {
    cli()
        .assert()
        .code(2)
        .stdout(predicates::str::is_empty())
        .stderr(
            contains("Prowlarr from the terminal")
                .and(contains("Usage: prowlarr"))
                .and(contains("Commands:")),
        );
}

#[test]
fn logs_list_help_names_every_level_and_sort_direction() {
    cli()
        .args(["logs", "list", "--help"])
        .assert()
        .success()
        .stdout(
            contains("[possible values: fatal, error, warn, info, debug, trace]").and(contains(
                "[possible values: default, ascending, descending]",
            )),
        );
}

#[test]
fn indexers_triage_help_names_the_window_and_history_limit_options() {
    cli()
        .args(["indexers", "triage", "--help"])
        .assert()
        .success()
        .stdout(
            contains("--start <START>")
                .and(contains("--end <END>"))
                .and(contains("--history-limit <HISTORY_LIMIT>"))
                .and(contains("[default: 10]"))
                .and(contains("without testing it")),
        );
}

#[test]
fn applications_sync_check_help_states_tag_eligibility_and_sync_options() {
    cli()
        .args(["applications", "sync-check", "--help"])
        .assert()
        .success()
        .stdout(
            contains("eligible for every enabled indexer")
                .and(contains("share at least one tag"))
                .and(contains("--sync"))
                .and(contains("--force-sync"))
                .and(contains("--timeout <SECONDS>"))
                .and(contains("[default: 300]")),
        );
}

#[test]
fn help_lists_the_global_options_under_their_own_heading_with_their_variables() {
    cli().arg("--help").assert().success().stdout(
        contains("Global options:")
            .and(contains("-o, --output <OUTPUT>"))
            .and(contains("-y, --yes"))
            .and(contains("[env: PROWLARR_CONFIG]"))
            .and(contains("[env: PROWLARR_BASE_URL]"))
            .and(contains("[env: PROWLARR_API_KEY]")),
    );
}

#[test]
fn help_never_prints_the_api_key_or_base_url_from_the_environment() {
    for help in ["--help", "-h"] {
        spawn()
            .env("PROWLARR_API_KEY", "sentinel-help-api-key")
            .env("PROWLARR_BASE_URL", "https://sentinel-help.invalid")
            .args(["indexers", "list", help])
            .assert()
            .success()
            .stdout(contains("[env: PROWLARR_API_KEY]").and(contains("sentinel-help").not()));
    }
}

#[test]
fn main_commands_show_examples_in_their_long_help() {
    for (command, example) in [
        (&["status"][..], "prowlarr status"),
        (&["indexers", "list"][..], "prowlarr indexers list"),
        (&["releases", "search"][..], "prowlarr releases search"),
        (&["releases", "grab"][..], "prowlarr releases grab"),
        (&["commands", "run"][..], "prowlarr commands run"),
        (&["history", "list"][..], "prowlarr history list"),
        (&["backups", "list"][..], "prowlarr backups list"),
    ] {
        cli()
            .args(command)
            .arg("--help")
            .assert()
            .success()
            .stdout(contains("Examples:").and(contains(example)));
    }
}
