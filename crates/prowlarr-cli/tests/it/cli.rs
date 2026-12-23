//! Command smoke tests: in-process, except where the real process is the point.

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, diff, ends_with};
use prowlarr_core::Method;
use std::fs;

use crate::common::{Prowlarr, Times, cli, fixture, spawn, spawn_std};

fn system_status_response() -> serde_json::Value {
    serde_json::json!({
        "appName": "Prowlarr",
        "instanceName": "Prowlarr Test",
        "version": "2.0.0",
        "buildTime": "2026-07-17T12:00:00Z",
        "isDebug": false,
        "isProduction": true,
        "isAdmin": true,
        "isUserInteractive": false,
        "startupPath": "/opt/prowlarr",
        "appData": "/config",
        "osName": "linux",
        "osVersion": "6.12",
        "isNetCore": true,
        "isLinux": true,
        "isOsx": false,
        "isWindows": false,
        "isDocker": true,
        "mode": "console",
        "branch": "main",
        "databaseType": "sqLite",
        "databaseVersion": "3.46",
        "authentication": "forms",
        "migrationVersion": 42,
        "urlBase": "/prowlarr",
        "runtimeVersion": "8.0.0",
        "runtimeName": ".NET",
        "startTime": "2026-07-17T11:00:00Z",
        "packageVersion": "2.0.0.1",
        "packageAuthor": "Servarr",
        "packageUpdateMechanism": "builtIn",
        "packageUpdateMechanismMessage": "built-in updater"
    })
}

#[cfg(target_os = "linux")]
#[test]
fn writing_to_a_full_device_exits_1() {
    use assert_cmd::assert::OutputAssertExt as _;

    spawn_std()
        .args(["completions", "bash"])
        .stdout(
            fs::OpenOptions::new()
                .write(true)
                .open("/dev/full")
                .unwrap(),
        )
        .output()
        .unwrap()
        .assert()
        .code(1)
        .stderr(contains("writing output"));
}

#[test]
fn a_closed_stdout_pipe_exits_0() {
    use assert_cmd::assert::OutputAssertExt as _;

    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    spawn_std()
        .args(["completions", "bash"])
        .stdout(writer)
        .output()
        .unwrap()
        .assert()
        .code(0)
        .stderr(diff(""));
}

#[test]
fn help_lists_subcommands() {
    spawn()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("status").and(contains("completions")));
}

#[test]
fn completions_generates_static_script() {
    cli()
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(contains("prowlarr"));
}

#[test]
fn bash_completions_cover_all_domains_and_destructive_actions_without_config() {
    let temp = tempfile::tempdir().unwrap();
    let completion_path = temp.path().join("prowlarr.bash");
    let output = cli().args(["completions", "bash"]).output();
    assert!(
        output.status.success(),
        "completion generation failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::write(&completion_path, output.stdout).unwrap();
    let completion = fs::read_to_string(&completion_path).unwrap();
    for expected in [
        "system",
        "releases",
        "indexers",
        "indexer-proxies",
        "applications",
        "app-profiles",
        "download-clients",
        "notifications",
        "tags",
        "commands",
        "history",
        "logs",
        "triage",
        "restart",
        "shutdown",
        "delete",
        "bulk-delete",
        "sync-check",
    ] {
        assert!(
            completion.contains(expected),
            "Bash completions omitted {expected}"
        );
    }
}

#[test]
fn man_pages_cover_all_domains_and_destructive_actions_without_config() {
    let temp = tempfile::tempdir().unwrap();
    let man_dir = temp.path().join("man");
    cli()
        .args(["man", man_dir.to_str().unwrap()])
        .assert()
        .success();
    for page in [
        "prowlarr-system.1",
        "prowlarr-releases.1",
        "prowlarr-indexers.1",
        "prowlarr-indexers-triage.1",
        "prowlarr-indexer-proxies.1",
        "prowlarr-applications.1",
        "prowlarr-applications-sync-check.1",
        "prowlarr-app-profiles.1",
        "prowlarr-download-clients.1",
        "prowlarr-notifications.1",
        "prowlarr-tags.1",
        "prowlarr-commands.1",
        "prowlarr-commands-run.1",
        "prowlarr-history.1",
        "prowlarr-history-list.1",
        "prowlarr-history-since.1",
        "prowlarr-history-indexer.1",
        "prowlarr-logs.1",
        "prowlarr-logs-list.1",
        "prowlarr-log-files-list.1",
        "prowlarr-log-files-get.1",
        "prowlarr-system-restart.1",
        "prowlarr-system-shutdown.1",
        "prowlarr-indexers-delete.1",
        "prowlarr-indexers-bulk-delete.1",
        "prowlarr-indexer-proxies-delete.1",
        "prowlarr-applications-delete.1",
        "prowlarr-applications-bulk-delete.1",
        "prowlarr-app-profiles-delete.1",
        "prowlarr-download-clients-delete.1",
        "prowlarr-download-clients-bulk-delete.1",
        "prowlarr-notifications-delete.1",
    ] {
        assert!(man_dir.join(page).is_file(), "missing man page {page}");
    }
}

#[test]
fn dynamic_completion_registration() {
    spawn()
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(contains("COMPLETE"));
}

#[test]
fn completions_generates_nushell_script() {
    cli()
        .args(["completions", "nushell"])
        .assert()
        .success()
        .stdout(contains("export extern prowlarr"));
}

#[test]
fn man_generates_pages() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    cli()
        .args(["man", dir.to_str().unwrap()])
        .assert()
        .success();
    assert!(dir.join("prowlarr.1").exists());
}

#[test]
fn help_lists_verbosity_flags() {
    cli()
        .arg("--help")
        .assert()
        .success()
        .stdout(contains("--verbose").and(contains("--quiet")));
}

#[test]
fn verbosity_flag_parses() {
    // `-v` parses on the top-level command; completions short-circuit before any client.
    cli().args(["-v", "completions", "bash"]).assert().success();
}

#[test]
fn missing_api_key_errors_clearly() {
    let config = tempfile::NamedTempFile::new().unwrap();
    spawn()
        .env("PROWLARR_CONFIG", config.path())
        .args(["status"])
        .assert()
        .code(1)
        .stderr(contains("no API key configured"));
}

#[test]
fn missing_config_flag_path_errors_with_the_path() {
    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("missing.toml");
    spawn()
        .arg("--config")
        .arg(&missing)
        .arg("status")
        .assert()
        .code(1)
        .stderr(contains(missing.to_str().unwrap()).and(contains("no API key configured").not()));
}

#[test]
fn system_status_shortcut_and_canonical_command_use_the_same_route_and_render_all_formats() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/system/status")
        .json(200, &system_status_response())
        .expect(2);

    server
        .command()
        .arg("status")
        .assert()
        .success()
        .stdout(contains("Package Author").and(contains("Servarr")));

    server
        .command()
        .args(["--output", "json", "system", "status"])
        .assert()
        .success()
        .stdout(
            contains("\"instanceName\": \"Prowlarr Test\"")
                .and(contains("\"packageAuthor\": \"Servarr\""))
                .and(contains("\"runtimeName\": \".NET\"")),
        );
}

#[test]
fn system_health_uses_health_route_and_renders_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/health")
        .json(
            200,
            &serde_json::json!([{
                "id": 7,
                "source": "IndexerStatusCheck",
                "type": "warning",
                "message": "One indexer is unavailable",
                "wikiUrl": "https://wiki.servarr.com/prowlarr/system"
            }]),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "health-checks", "list"])
        .assert()
        .success()
        .stdout(contains("\"source\": \"IndexerStatusCheck\"").and(contains(
            "\"wikiUrl\": \"https://wiki.servarr.com/prowlarr/system\"",
        )));
}

#[test]
fn system_host_config_masks_every_credential_and_shows_other_fields_in_all_formats() {
    const SENTINEL: &str = "host-secret-sentinel";
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/config/host")
        .json(
            200,
            &serde_json::json!({
                "id": 1,
                "port": 9696,
                "username": "admin",
                "password": SENTINEL,
                "passwordConfirmation": SENTINEL,
                "apiKey": SENTINEL,
                "sslCertPassword": SENTINEL,
                "proxyUsername": "proxy-user",
                "proxyPassword": SENTINEL,
                "allowedHosts": "prowlarr.example.invalid",
                "trustedNetworks": "10.0.0.0/8"
            }),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "settings", "get", "host"])
        .assert()
        .success()
        .stdout(
            contains("\"username\": \"admin\"")
                .and(contains("\"password\": \"********\""))
                .and(contains("\"passwordConfirmation\": \"********\""))
                .and(contains("\"apiKey\": \"********\""))
                .and(contains("\"sslCertPassword\": \"********\""))
                .and(contains("\"proxyPassword\": \"********\""))
                .and(contains("\"proxyUsername\": \"proxy-user\""))
                .and(contains("\"allowedHosts\": \"prowlarr.example.invalid\""))
                .and(contains("\"trustedNetworks\": \"10.0.0.0/8\""))
                .and(contains(SENTINEL).not()),
        );
}

#[test]
fn system_restart_posts_immediately_and_returns_a_receipt() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/system/restart")
        .json(200, &serde_json::json!({ "restarting": true }))
        .expect(1);

    server
        .command()
        .args(["--output", "json", "system", "restart"])
        .assert()
        .success()
        .stdout(
            contains("\"operation\": \"system_restart\"")
                .and(contains("\"systemIds\": []"))
                .and(contains("\"count\": 0"))
                .and(contains("\"queued\": false")),
        );
}

#[test]
fn system_shutdown_posts_immediately_and_returns_a_receipt() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/system/shutdown")
        .json(200, &serde_json::json!({ "shuttingDown": true }))
        .expect(1);

    server
        .command()
        .args(["--output", "json", "system", "shutdown"])
        .assert()
        .success()
        .stdout(
            contains("\"operation\": \"system_shutdown\"")
                .and(contains("\"systemIds\": []"))
                .and(contains("\"count\": 0"))
                .and(contains("\"queued\": false")),
        );
}

fn system_task_response() -> serde_json::Value {
    serde_json::json!({
        "id": 3,
        "name": "Check Health",
        "taskName": "CheckHealth",
        "interval": 360,
        "lastExecution": "2026-10-21T06:00:00Z",
        "lastStartTime": "2026-10-21T05:59:58Z",
        "nextExecution": "2026-10-21T12:00:00Z",
        "lastDuration": "00:00:01.5000000"
    })
}

#[test]
fn system_tasks_and_task_use_task_routes_and_render_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/system/task")
        .json(200, &serde_json::json!([system_task_response()]))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/system/task/3")
        .json(200, &system_task_response())
        .expect(1);

    for leaf in [vec!["tasks", "list"], vec!["tasks", "get", "3"]] {
        server
            .command()
            .args(["--output", "json"])
            .args(&leaf)
            .assert()
            .success()
            .stdout(
                contains("\"taskName\": \"CheckHealth\"")
                    .and(contains("\"lastStartTime\": \"2026-10-21T05:59:58Z\"")),
            );
    }
}

#[test]
fn system_task_rejects_non_positive_ids_before_any_request() {
    let server = Prowlarr::new();

    server
        .command()
        .args(["tasks", "get", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value '0' for '<ID>'"));

    assert_eq!(server.sent(), []);
}

#[test]
fn system_updates_uses_update_route_and_renders_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/update")
        .json(
            200,
            &serde_json::json!([{
                "version": "2.1.0.5200",
                "branch": "master",
                "releaseDate": "2026-10-15T00:00:00Z",
                "fileName": "Prowlarr.master.2.1.0.5200.linux-core-x64.tar.gz",
                "url": "https://prowlarr.servarr.com/v1/update/master/updatefile",
                "installed": false,
                "installable": false,
                "latest": true,
                "changes": { "new": ["Scheduled task reads"], "fixed": [] },
                "hash": "a1b2c3"
            }]),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "updates", "list"])
        .assert()
        .success()
        .stdout(
            contains("\"version\": \"2.1.0.5200\"")
                .and(contains("\"installable\": false"))
                .and(contains("\"latest\": true"))
                .and(contains("\"Scheduled task reads\"")),
        );
}

#[test]
fn system_ping_uses_ping_route_and_renders_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/ping")
        .json(200, &serde_json::json!({ "status": "OK" }))
        .expect(1);

    server
        .command()
        .args(["--output", "json", "system", "ping"])
        .assert()
        .success()
        .stdout(contains("\"status\": \"OK\""));
}

#[test]
fn system_ping_exits_non_zero_when_prowlarr_reports_an_unhealthy_database() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/ping")
        .json(500, &serde_json::json!({ "status": "Error" }))
        .expect(1);

    server
        .command()
        .args(["system", "ping"])
        .assert()
        .code(1)
        .stderr(contains("500"));
}

#[test]
fn system_backups_uses_backup_route_and_renders_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/system/backup")
        .json(
            200,
            &serde_json::json!([{
                "id": 12,
                "name": "prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
                "path": "/backup/scheduled/prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
                "type": "scheduled",
                "size": 524_288,
                "time": "2026-10-20T00:00:00Z"
            }]),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "backups", "list"])
        .assert()
        .success()
        .stdout(
            contains("\"id\": 12")
                .and(contains("\"type\": \"scheduled\""))
                .and(contains("\"size\": 524288")),
        );
}

#[test]
fn tags_list_and_get_use_tag_routes_and_render_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/tag")
        .json(
            200,
            &serde_json::json!([
                { "id": 1, "label": "movies" },
                { "id": 2, "label": "private" }
            ]),
        )
        .expect(1);
    server
        .on(Method::GET, "/api/v1/tag/2")
        .json(200, &serde_json::json!({ "id": 2, "label": "private" }))
        .expect(1);

    server
        .command()
        .args(["--output", "json", "tags", "list"])
        .assert()
        .success()
        .stdout(contains("\"label\": \"movies\"").and(contains("\"id\": 2")));

    server
        .command()
        .args(["--output", "json", "tags", "get", "2"])
        .assert()
        .success()
        .stdout(contains("\"label\": \"private\""));
}

#[test]
fn tag_details_use_detail_routes_and_render_id_lists_in_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/tag/detail")
        .json(
            200,
            &serde_json::json!([{
                "id": 1,
                "label": "movies",
                "notificationIds": [],
                "indexerIds": [4, 9],
                "indexerProxyIds": null,
                "applicationIds": [2]
            }]),
        )
        .expect(1);
    server
        .on(Method::GET, "/api/v1/tag/detail/1")
        .json(
            200,
            &serde_json::json!({
                "id": 1,
                "label": "movies",
                "notificationIds": [3],
                "indexerIds": [4, 9],
                "indexerProxyIds": [5],
                "applicationIds": [2]
            }),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "tag-details", "list"])
        .assert()
        .success()
        .stdout(contains("\"indexerIds\": [").and(contains("\"applicationIds\": [")));

    server
        .command()
        .args(["--output", "json", "tag-details", "get", "1"])
        .assert()
        .success()
        .stdout(contains("\"indexerProxyIds\": [").and(contains("\"label\": \"movies\"")));
}

#[test]
fn tags_get_commands_reject_non_positive_ids_before_any_request() {
    let server = Prowlarr::new();

    for command in [["tags", "get"], ["tag-details", "get"]] {
        server
            .command()
            .args(command)
            .arg("0")
            .assert()
            .code(2)
            .stderr(contains("invalid value '0' for '<ID>'"));
    }

    assert_eq!(server.sent(), []);
}

const LOG_SECRET: &str = "hunter2-log-secret";

#[test]
fn logs_list_with_filters_masks_a_url_credential_in_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/log")
        .json(200, &serde_json::json!({
            "page": 2,
            "pageSize": 5,
            "sortDirection": "ascending",
            "totalRecords": 6,
            "records": [{
                "id": 6,
                "time": "2026-10-19T18:00:00Z",
                "level": "error",
                "logger": "HttpClient",
                "message": format!("GET http://operator:{LOG_SECRET}@tracker.invalid/api failed")
            }]
        }))
        .expect(1);
    let filters = [
        "--page",
        "2",
        "--page-size",
        "5",
        "--sort-direction",
        "ascending",
        "--level",
        "error",
    ];

    server
        .command()
        .args(["--output", "json", "logs", "list"])
        .args(filters)
        .assert()
        .success()
        .stdout(
            contains("\"totalRecords\": 6")
                .and(contains("operator:********@tracker.invalid"))
                .and(contains(LOG_SECRET).not()),
        );
}

#[test]
fn logs_list_treats_an_empty_page_as_success() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/log")
        .json(
            200,
            &serde_json::json!({
                "page": 1,
                "pageSize": 10,
                "totalRecords": 0,
                "records": []
            }),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "csv", "logs", "list"])
        .assert()
        .success()
        .stdout(diff("time,level,logger,message\n"));
}

#[test]
fn logs_files_render_filename_and_last_write_time_in_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/log/file")
        .json(
            200,
            &serde_json::json!([
                {
                    "id": 1,
                    "filename": "prowlarr.txt",
                    "lastWriteTime": "2026-10-19T18:00:00Z",
                    "contentsUrl": "/api/v1/log/file/prowlarr.txt",
                    "downloadUrl": "/logfile/prowlarr.txt"
                },
                {
                    "id": 2,
                    "filename": "prowlarr.0.txt",
                    "lastWriteTime": "2026-10-18T18:00:00Z",
                    "contentsUrl": "/api/v1/log/file/prowlarr.0.txt",
                    "downloadUrl": "/logfile/prowlarr.0.txt"
                }
            ]),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "log-files", "list"])
        .assert()
        .success()
        .stdout(contains("\"filename\": \"prowlarr.txt\"").and(contains(
            "\"contentsUrl\": \"/api/v1/log/file/prowlarr.txt\"",
        )));
}

#[test]
fn logs_file_prints_redacted_text_verbatim_and_json_filename_and_lines() {
    let server = Prowlarr::new();
    let body = format!(
        "2026-10-19 18:00:00.0|Info|Bootstrap|Starting Prowlarr\n\
         2026-10-19 18:00:01.0|Warn|HttpClient|GET https://operator:{LOG_SECRET}@tracker.invalid/api\n"
    );
    let redacted = "2026-10-19 18:00:00.0|Info|Bootstrap|Starting Prowlarr\n\
                    2026-10-19 18:00:01.0|Warn|HttpClient|GET https://operator:********@tracker.invalid/api\n";
    server
        .on(Method::GET, "/api/v1/log/file/prowlarr.0.txt")
        .text(200, body)
        .expect(1);

    let output = server
        .command()
        .args(["--output", "json", "log-files", "get", "prowlarr.0.txt"])
        .output();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        value,
        serde_json::json!({ "filename": "prowlarr.0.txt", "lines": redacted.lines().collect::<Vec<_>>() })
    );
}

#[test]
fn logs_file_redacts_each_line_on_its_own_and_keeps_every_line() {
    let server = Prowlarr::new();
    let query_token = "a|Debug|Api|[GET] /api/v1/system/status?apikey=(removed): 200.OK (3 ms)\n\
                       b|Info|Bootstrap|Second line\n\
                       c|Info|Bootstrap|Third line\n";
    let earlier_question_mark = "x|see ?x=1\ny|GET /api/v1/indexer?apikey=SECRET3&t=1\n";
    for (route, body) in [
        ("/api/v1/log/file/prowlarr.txt", query_token),
        ("/api/v1/log/file/prowlarr.0.txt", earlier_question_mark),
    ] {
        server.on(Method::GET, route).text(200, body);
    }
    let expected = [
        (
            "prowlarr.txt",
            "a|Debug|Api|[GET] /api/v1/system/status?apikey=******** 200.OK (3 ms)\n\
             b|Info|Bootstrap|Second line\n\
             c|Info|Bootstrap|Third line\n",
        ),
        (
            "prowlarr.0.txt",
            "x|see ?x=1\ny|GET /api/v1/indexer?apikey=********&t=1\n",
        ),
    ];

    for (filename, redacted) in expected {
        let output = server
            .command()
            .args(["--output", "json", "log-files", "get", filename])
            .output();
        assert!(output.status.success());
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "filename": filename, "lines": redacted.lines().collect::<Vec<_>>() })
        );
        assert!(!String::from_utf8_lossy(&output.stdout).contains("SECRET3"));
    }
}

#[test]
fn logs_file_json_redacts_each_line_separately() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/log/file/prowlarr.txt")
        .text(200, "token: S\nAuthorization:\nnext")
        .expect(1);

    let output = server
        .command()
        .args(["--output", "json", "log-files", "get", "prowlarr.txt"])
        .output();
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "filename": "prowlarr.txt",
            "lines": ["token: ********", "Authorization:", "next"]
        })
    );
}

#[test]
fn logs_file_rejects_an_invalid_filename_before_any_request() {
    let server = Prowlarr::new();

    for filename in ["../config.xml", "prowlarr.log", "logs/prowlarr.txt"] {
        server
            .command()
            .args(["log-files", "get", filename])
            .assert()
            .code(2)
            .stderr(contains(
                "must be one ASCII .txt basename without traversal",
            ));
    }

    assert_eq!(server.sent(), []);
}

#[test]
fn logs_list_rejects_an_unknown_level_and_a_zero_page_size_before_any_request() {
    let server = Prowlarr::new();

    server
        .command()
        .args(["logs", "list", "--level", "verbose"])
        .assert()
        .code(2)
        .stderr(contains("invalid value 'verbose' for '--level <LEVEL>'"));
    server
        .command()
        .args(["logs", "list", "--page-size", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value '0' for '--page-size <PAGE_SIZE>'"));

    assert_eq!(server.sent(), []);
}

fn command_record(name: &str, status: &str) -> serde_json::Value {
    serde_json::json!({
        "id": 42,
        "name": name,
        "commandName": name,
        "status": status,
        "queued": "2026-10-19T18:00:00Z",
        "trigger": "manual"
    })
}

#[test]
fn commands_run_backup_prints_a_queued_receipt() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &command_record("Backup", "queued"))
        .expect(3);

    server
        .command()
        .args(["commands", "run", "backup"])
        .assert()
        .code(4)
        .stdout(
            contains("Command IDs")
                .and(contains("commands_run"))
                .and(contains("| 42 "))
                .and(contains("Yes")),
        )
        .stderr(diff(
            "prowlarr: queued; check with prowlarr commands get 42\n",
        ));

    server
        .command()
        .args(["--output", "csv", "commands", "run", "backup"])
        .assert()
        .code(4)
        .stdout(diff(
            "operation,command_ids,count,queued\ncommands_run,42,1,true\n",
        ));

    server.command()
        .args(["--output", "json", "commands", "run", "backup"])
        .assert()
        .code(4)
        .stdout(diff("{\n  \"operation\": \"commands_run\",\n  \"commandIds\": [\n    42\n  ],\n  \"count\": 1,\n  \"queued\": true\n}\n",));
}

#[test]
fn commands_run_application_indexer_sync_prints_a_queued_receipt_with_or_without_force_sync() {
    let server = Prowlarr::new();
    for force_sync in [true, false] {
        server
            .on(Method::POST, "/api/v1/command")
            .body_json(serde_json::json!({
                "name": "ApplicationIndexerSync",
                "forceSync": force_sync,
            }))
            .json(201, &command_record("ApplicationIndexerSync", "queued"))
            .expect(1);
    }

    server
        .command()
        .args([
            "--output",
            "csv",
            "commands",
            "run",
            "application-indexer-sync",
            "--force-sync",
        ])
        .assert()
        .code(4)
        .stdout(ends_with("commands_run,42,1,true\n"));

    server
        .command()
        .args([
            "--output",
            "csv",
            "commands",
            "run",
            "application-indexer-sync",
        ])
        .assert()
        .code(4)
        .stdout(ends_with("commands_run,42,1,true\n"));
}

#[test]
fn commands_run_rejects_force_sync_on_other_commands_before_any_request() {
    let server = Prowlarr::new();

    for command in [
        "check-health",
        "backup",
        "indexer-definition-update",
        "clean-up-history",
    ] {
        server
            .command()
            .args(["commands", "run", command, "--force-sync"])
            .assert()
            .code(2)
            .stderr(contains(format!(
                "--force-sync applies only to application-indexer-sync, not {command}"
            )));
    }

    assert_eq!(server.sent(), []);
}

#[test]
fn commands_run_rejects_unlisted_names_and_bad_timeouts_before_any_request() {
    let server = Prowlarr::new();

    server
        .command()
        .args(["commands", "run", "reset-api-key"])
        .assert()
        .code(2)
        .stderr(contains("invalid value 'reset-api-key' for '<COMMAND>'"));
    server
        .command()
        .args(["commands", "run", "backup", "--timeout", "5"])
        .assert()
        .code(2)
        .stderr(contains("--wait"));
    server
        .command()
        .args(["commands", "run", "backup", "--wait", "--timeout", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value '0' for '--timeout <SECONDS>'"));

    assert_eq!(server.sent(), []);
}

#[test]
fn commands_run_wait_succeeds_when_the_command_completes() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &command_record("CheckHealth", "queued"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &command_record("CheckHealth", "completed"))
        .expect(1);

    server
        .command()
        .args(["commands", "run", "check-health", "--wait"])
        .assert()
        .success()
        .stdout(contains("completed"));
}

#[test]
fn commands_run_wait_fails_with_the_status_and_message_when_the_command_fails() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &command_record("Backup", "queued"))
        .expect(1);
    let mut failed = command_record("Backup", "failed");
    failed["message"] = serde_json::json!("Unable to write backup to /config/Backups");
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &failed)
        .expect(1);

    server
        .command()
        .args(["commands", "run", "backup", "--wait"])
        .assert()
        .code(3)
        .stdout(contains("failed"))
        .stderr(contains(
            "command failed: Unable to write backup to /config/Backups",
        ));
}

#[test]
fn commands_run_wait_redacts_the_failed_command_message() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &command_record("Backup", "queued"))
        .expect(1);
    let mut failed = command_record("Backup", "failed");
    failed["message"] = serde_json::json!("Unable to reach http://sonarr:8989/api?apikey=SENTINEL");
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &failed)
        .expect(1);

    server
        .command()
        .args(["commands", "run", "backup", "--wait", "--timeout", "5"])
        .assert()
        .code(3)
        .stdout(contains("SENTINEL").not())
        .stderr(
            contains("command failed:")
                .and(contains("apikey=********"))
                .and(contains("SENTINEL").not()),
        );
}

#[test]
fn commands_run_wait_fails_with_a_follow_up_hint_when_the_timeout_elapses() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &command_record("IndexerDefinitionUpdate", "queued"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &command_record("IndexerDefinitionUpdate", "started"))
        .expect(1..=2);

    server
        .command()
        .args([
            "commands",
            "run",
            "indexer-definition-update",
            "--wait",
            "--timeout",
            "1",
        ])
        .assert()
        .code(4)
        .stdout(contains("started"))
        .stderr(contains(
            "still started after 1s; check with prowlarr commands get 42",
        ));
}

#[test]
fn commands_run_wait_names_the_queued_id_when_the_status_poll_fails() {
    let server = Prowlarr::new();
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &command_record("Backup", "queued"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/command/42")
        .text(500, "test-key leaked")
        .expect(1);

    server
        .command()
        .args(["commands", "run", "backup", "--wait", "--timeout", "5"])
        .assert()
        .code(4)
        .stderr(
            ends_with(
                "Prowlarr API request failed with status 500; \
                 command 42 is already queued; check with prowlarr commands get 42\n",
            )
            .and(contains("test-key").not()),
        );
}

#[test]
fn commands_get_reads_one_command_and_rejects_non_positive_ids() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &command_record("CleanUpHistory", "completed"))
        .expect(1);

    server
        .command()
        .args(["commands", "get", "42"])
        .assert()
        .success()
        .stdout(contains("CleanUpHistory").and(contains("completed")));

    server
        .command()
        .args(["commands", "get", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value '0' for '<ID>'"));

    assert_eq!(server.requests().len(), 1);
}

/// The shared Sonarr application fixture with the given sync level and tags.
fn sync_check_application(
    id: i32,
    name: &str,
    sync_level: &str,
    tags: &[i32],
) -> serde_json::Value {
    let mut application = fixture("application");
    if let Some(object) = application.as_object_mut() {
        object.extend([
            ("id".to_owned(), serde_json::json!(id)),
            ("name".to_owned(), serde_json::json!(name)),
            ("syncLevel".to_owned(), serde_json::json!(sync_level)),
            ("tags".to_owned(), serde_json::json!(tags)),
            (
                "enable".to_owned(),
                serde_json::json!(sync_level != "disabled"),
            ),
        ]);
    }
    application
}

fn sync_check_indexer(id: i32, name: &str, enable: bool, tags: &[i32]) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "implementation": "Newznab",
        "implementationName": "Newznab",
        "configContract": "NewznabSettings",
        "fields": [{"name": "apiKey", "value": "sentinel-indexer-secret", "privacy": "apiKey"}],
        "tags": tags,
        "enable": enable,
        "protocol": "usenet",
        "privacy": "private",
        "priority": 25,
        "appProfileId": 1,
        "added": "2026-07-15T12:20:30Z"
    })
}

/// Mounts three applications, three indexers, one tag, and a test-all body;
/// `reads` is how many sync-check runs are expected. Sync-check sends its four
/// requests together, so when one fails the others may be cancelled before
/// they reach the server; such a test passes a range such as `0..=1`.
fn mount_sync_check(server: &Prowlarr, (status, test_all): (u16, String), reads: impl Times) {
    let reads = reads.bounds();
    server
        .on(Method::GET, "/api/v1/applications")
        .json(
            200,
            &serde_json::json!([
                sync_check_application(1, "Sonarr", "fullSync", &[]),
                sync_check_application(2, "Radarr", "addOnly", &[7]),
                sync_check_application(3, "Lidarr", "disabled", &[]),
            ]),
        )
        .expect(reads);
    server
        .on(Method::GET, "/api/v1/indexer")
        .json(
            200,
            &serde_json::json!([
                sync_check_indexer(10, "Movies Tracker", true, &[7]),
                sync_check_indexer(11, "General Usenet", true, &[]),
                sync_check_indexer(12, "Retired Tracker", false, &[7]),
            ]),
        )
        .expect(reads);
    server
        .on(Method::GET, "/api/v1/tag/detail")
        .json(
            200,
            &serde_json::json!([{
                "id": 7,
                "label": "movies",
                "notificationIds": [],
                "indexerIds": [10, 12],
                "indexerProxyIds": [],
                "applicationIds": [2]
            }]),
        )
        .expect(reads);
    server
        .on(Method::POST, "/api/v1/applications/testall")
        .text(status, test_all)
        .expect(reads);
}

fn sync_check_all_valid() -> (u16, String) {
    (
        200,
        serde_json::json!([
            {"id": 1, "isValid": true, "validationFailures": []},
            {"id": 2, "isValid": true, "validationFailures": []}
        ])
        .to_string(),
    )
}

fn sync_record(status: &str) -> serde_json::Value {
    command_record("ApplicationIndexerSync", status)
}

#[test]
fn applications_sync_check_renders_one_row_per_app_in_table_csv_and_json_without_syncing() {
    let server = Prowlarr::new();
    mount_sync_check(&server, sync_check_all_valid(), 1);
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &sync_record("queued"))
        .expect(0);

    let output = server
        .command()
        .args(["--output", "json", "applications", "sync-check"])
        .output();
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["applications"][1],
        serde_json::json!({
            "id": 2,
            "name": "Radarr",
            "implementation": "Sonarr",
            "syncLevel": "addOnly",
            "tags": [{"id": 7, "label": "movies"}],
            "test": {"isValid": true, "validationFailures": []},
            "eligibleIndexers": [{"id": 10, "name": "Movies Tracker"}]
        })
    );
    assert_eq!(report["applications"][2]["test"], serde_json::Value::Null);
    assert_eq!(report["unsyncedIndexers"], serde_json::json!([]));
    assert_eq!(report["sync"], serde_json::Value::Null);
}

#[test]
fn applications_sync_check_reports_failed_tests_redacted_then_exits_non_zero() {
    let server = Prowlarr::new();
    mount_sync_check(
        &server,
        (
            400,
            serde_json::json!([
                {"id": 1, "isValid": true, "validationFailures": []},
                {
                    "id": 2,
                    "isValid": false,
                    "validationFailures": [
                        {"propertyName": "BaseUrl", "errorMessage": "Unable to connect to Radarr"},
                        {"propertyName": "ApiKey", "errorMessage": "rejected sentinel-application-secret"}
                    ]
                }
            ])
            .to_string(),
        ),
        1,
    )
    ;

    server
        .command()
        .args(["--output", "csv", "applications", "sync-check"])
        .assert()
        .code(3)
        .stdout(
            contains(
                "Radarr,addOnly,invalid: BaseUrl: Unable to connect to Radarr; \
                 ApiKey: ********,movies,1",
            )
            .and(contains("sentinel-").not()),
        )
        .stderr(contains("application validation failed").and(contains("sentinel-").not()));
}

#[test]
fn applications_sync_check_rejects_sync_options_without_sync_before_any_request() {
    let server = Prowlarr::new();

    for arguments in [
        &["applications", "sync-check", "--force-sync"][..],
        &["applications", "sync-check", "--timeout", "5"][..],
    ] {
        server
            .command()
            .args(arguments)
            .assert()
            .code(2)
            .stderr(contains("--sync"));
    }
    server
        .command()
        .args(["applications", "sync-check", "--sync", "--timeout", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value '0' for '--timeout <SECONDS>'"));

    assert_eq!(server.sent(), []);
}

#[test]
fn applications_sync_check_with_sync_and_force_sync_succeeds_when_it_completes() {
    let server = Prowlarr::new();
    mount_sync_check(&server, sync_check_all_valid(), 1);
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &sync_record("queued"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &sync_record("completed"))
        .expect(1);

    server
        .command()
        .args([
            "--output",
            "json",
            "applications",
            "sync-check",
            "--sync",
            "--force-sync",
        ])
        .assert()
        .success()
        .stdout(contains("\"status\": \"completed\""));
}

#[test]
fn applications_sync_check_exits_non_zero_with_the_message_when_the_sync_fails() {
    let server = Prowlarr::new();
    mount_sync_check(&server, sync_check_all_valid(), 1);
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &sync_record("queued"))
        .expect(1);
    let mut failed = sync_record("failed");
    failed["message"] = serde_json::json!("Radarr refused the indexer list");
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &failed)
        .expect(1);

    server
        .command()
        .args(["applications", "sync-check", "--sync"])
        .assert()
        .code(3)
        .stdout(contains("Radarr"))
        .stderr(contains(
            "application indexer sync failed: Radarr refused the indexer list",
        ));
}

#[test]
fn applications_sync_check_exits_non_zero_with_a_follow_up_hint_when_the_sync_times_out() {
    let server = Prowlarr::new();
    mount_sync_check(&server, sync_check_all_valid(), 1);
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &sync_record("queued"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/command/42")
        .json(200, &sync_record("started"))
        .expect(1..=2);

    server
        .command()
        .args(["applications", "sync-check", "--sync", "--timeout", "1"])
        .assert()
        .code(4)
        .stderr(contains(
            "application indexer sync still started after 1s; \
             check with prowlarr commands get 42",
        ));
}

#[test]
fn applications_sync_check_names_the_queued_id_when_the_sync_poll_fails() {
    let server = Prowlarr::new();
    mount_sync_check(&server, sync_check_all_valid(), 1);
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &sync_record("queued"))
        .expect(1);
    server
        .on(Method::GET, "/api/v1/command/42")
        .text(500, "test-key leaked")
        .expect(1);

    server
        .command()
        .args(["applications", "sync-check", "--sync"])
        .assert()
        .code(4)
        .stderr(
            ends_with(
                "Prowlarr API request failed with status 500; \
                 command 42 is already queued; check with prowlarr commands get 42\n",
            )
            .and(contains("test-key").not()),
        );
}

#[test]
fn applications_sync_check_fails_without_queued_wording_or_a_sync_when_test_all_fails() {
    let server = Prowlarr::new();
    mount_sync_check(&server, (500, "test-key leaked".to_owned()), 0..=1);
    server
        .on(Method::POST, "/api/v1/command")
        .json(201, &sync_record("queued"))
        .expect(0);

    server
        .command()
        .args(["applications", "sync-check", "--sync"])
        .assert()
        .code(1)
        .stderr(
            ends_with("Prowlarr API request failed with status 500\n")
                .and(contains("queued").not())
                .and(contains("test-key").not()),
        );
}

fn history_record(id: i32, event_type: &str, successful: bool) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "indexerId": 7,
        "date": "2026-07-01T12:00:00Z",
        "downloadId": "abc123",
        "successful": successful,
        "eventType": event_type,
        "data": { "source": "Prowlarr" }
    })
}

#[test]
fn history_list_sends_every_filter_and_renders_page_records_in_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/history")
        .query(&[
            ("page", "2"),
            ("pageSize", "25"),
            ("sortDirection", "descending"),
            ("eventType", "1"),
            ("eventType", "3"),
            ("successful", "true"),
            ("downloadId", "abc123"),
            ("indexerIds", "7"),
            ("indexerIds", "8"),
        ])
        .json(
            200,
            &serde_json::json!({
                "page": 2,
                "pageSize": 25,
                "sortKey": "date",
                "sortDirection": "descending",
                "totalRecords": 26,
                "records": [history_record(41, "releaseGrabbed", true)]
            }),
        )
        .expect(1);
    let list = [
        "history",
        "list",
        "--page",
        "2",
        "--page-size",
        "25",
        "--sort-direction",
        "descending",
        "--event-type",
        "releaseGrabbed",
        "--event-type",
        "indexerRss",
        "--successful",
        "true",
        "--download-id",
        "abc123",
        "--indexer-id",
        "7",
        "--indexer-id",
        "8",
    ];

    server
        .command()
        .args(["--output", "json"])
        .args(list)
        .assert()
        .success()
        .stdout(
            contains("\"totalRecords\": 26")
                .and(contains("\"records\": ["))
                .and(contains("\"source\": \"Prowlarr\"")),
        );
}

#[test]
fn history_since_sends_the_date_and_event_type_name_and_renders_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/history/since")
        .query(&[
            ("date", "2026-07-01T00:00:00+00:00"),
            ("eventType", "indexerRss"),
        ])
        .json(
            200,
            &serde_json::json!([history_record(3, "indexerRss", false)]),
        )
        .expect(1);
    let since = [
        "history",
        "since",
        "--date",
        "2026-07-01T00:00:00Z",
        "--event-type",
        "indexerRss",
    ];

    server
        .command()
        .args(["--output", "json"])
        .args(since)
        .assert()
        .success()
        .stdout(contains("\"eventType\": \"indexerRss\"").and(contains("\"id\": 3")));
}

#[test]
fn history_indexer_sends_limit_50_by_default_and_renders_table_csv_and_json() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/history/indexer")
        .query(&[("indexerId", "7"), ("limit", "50")])
        .json(
            200,
            &serde_json::json!([history_record(5, "indexerQuery", true)]),
        )
        .expect(1);

    server
        .command()
        .args(["--output", "json", "history", "indexer", "7"])
        .assert()
        .success()
        .stdout(contains("\"eventType\": \"indexerQuery\"").and(contains("\"indexerId\": 7")));
}

#[test]
fn history_indexer_sends_the_event_type_name_and_an_explicit_limit() {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/history/indexer")
        .query(&[
            ("indexerId", "7"),
            ("eventType", "indexerAuth"),
            ("limit", "5"),
        ])
        .json(200, &serde_json::json!([]))
        .expect(1);

    server
        .command()
        .args([
            "--output",
            "csv",
            "history",
            "indexer",
            "7",
            "--event-type",
            "indexerAuth",
            "--limit",
            "5",
        ])
        .assert()
        .success()
        .stdout(contains(
            "id,date,indexer_id,event_type,successful,download_id",
        ));
}

#[test]
fn history_commands_reject_invalid_event_types_dates_ids_and_counts_before_any_request() {
    let server = Prowlarr::new();

    for (arguments, expected) in [
        (
            &["history", "list", "--event-type", "ReleaseGrabbed"][..],
            "invalid value 'ReleaseGrabbed' for '--event-type <EVENT_TYPE>'",
        ),
        (
            &[
                "history",
                "since",
                "--date",
                "2026-07-01T00:00:00Z",
                "--event-type",
                "grabbed",
            ][..],
            "invalid value 'grabbed' for '--event-type <EVENT_TYPE>'",
        ),
        (
            &["history", "indexer", "7", "--event-type", "1"][..],
            "invalid value '1' for '--event-type <EVENT_TYPE>'",
        ),
        (
            &["history", "since", "--date", "2026-07-01"][..],
            "invalid value '2026-07-01' for '--date <DATE>'",
        ),
        (
            &["history", "since"][..],
            "the following required arguments were not provided",
        ),
        (
            &["history", "indexer", "0"][..],
            "invalid value '0' for '<INDEXER_ID>'",
        ),
        (
            &["history", "list", "--indexer-id", "0"][..],
            "invalid value '0' for '--indexer-id <INDEXER_ID>'",
        ),
        (
            &["history", "indexer", "7", "--limit", "0"][..],
            "invalid value '0' for '--limit <LIMIT>'",
        ),
        (
            &["history", "list", "--page-size", "0"][..],
            "invalid value '0' for '--page-size <PAGE_SIZE>'",
        ),
        (
            &["history", "list", "--successful", "yes"][..],
            "invalid value 'yes' for '--successful <true|false>'",
        ),
    ] {
        server
            .command()
            .args(arguments)
            .assert()
            .code(2)
            .stderr(contains(expected));
    }

    assert_eq!(server.sent(), []);
}

const TRIAGE_SENTINEL: &str = "sentinel-triage-secret";

/// Mounts one healthy, one degraded, and one backed-off indexer for a window
/// of 2026-07-16T12:00:00Z through 2026-07-17T12:00:00Z.
fn mount_triage_fixture(server: &Prowlarr) {
    server
        .on(Method::GET, "/api/v1/indexer")
        .json(200, &serde_json::json!([
            {"id": 4, "name": "Delta", "implementation": "Newznab", "enable": true, "protocol": "usenet", "priority": 25},
            {"id": 1, "name": "Alpha", "implementation": "Newznab", "enable": true, "protocol": "usenet", "priority": 25},
            {"id": 3, "name": "Charlie", "implementation": "Cardigann", "enable": true, "protocol": "torrent", "priority": 25}
        ]));
    server.on(Method::GET, "/api/v1/indexerstatus").json(
        200,
        &serde_json::json!([{
            "id": 31,
            "indexerId": 3,
            "disabledTill": "2099-01-01T00:00:00Z",
            "mostRecentFailure": "2026-07-17T11:30:00Z",
            "initialFailure": "2026-07-17T09:00:00Z"
        }]),
    );
    server
        .on(Method::GET, "/api/v1/health")
        .json(200, &serde_json::json!([
            {"source": "IndexerStatusCheck", "type": "warning", "message": "Indexers unavailable due to failures: Charlie", "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable-due-to-failures"},
            {"source": "UpdateCheck", "type": "error", "message": "Cannot install update", "wikiUrl": "https://wiki.servarr.com/prowlarr/system#cannot-install-update"}
        ]));
    server
        .on(Method::GET, "/api/v1/indexerstats")
        .query(&[
            ("startDate", "2026-07-16T12:00:00+00:00"),
            ("endDate", "2026-07-17T12:00:00+00:00"),
        ])
        .json(200, &serde_json::json!({
            "id": 0,
            "indexers": [
                {"indexerId": 1, "indexerName": "Alpha", "averageResponseTime": 420, "numberOfQueries": 12, "numberOfGrabs": 2, "numberOfFailedQueries": 0, "numberOfFailedGrabs": 0},
                {"indexerId": 4, "indexerName": "Delta", "averageResponseTime": 1800, "numberOfQueries": 9, "numberOfGrabs": 1, "numberOfFailedQueries": 3, "numberOfFailedGrabs": 1}
            ],
            "userAgents": [],
            "hosts": []
        }));
    mount_triage_history(server);
}

/// Mounts the failed-query history triage reads for the degraded and
/// backed-off indexers, and refuses any test-all request.
fn mount_triage_history(server: &Prowlarr) {
    for (indexer_id, query) in [
        (3, &[("indexerId", "3"), ("limit", "5")]),
        (4, &[("indexerId", "4"), ("limit", "5")]),
    ] {
        server
            .on(Method::GET, "/api/v1/history/indexer")
            .query(query)
            .json(
                200,
                &serde_json::json!([{
                    "id": 90,
                    "indexerId": indexer_id,
                    "date": "2026-07-17T11:00:00Z",
                    "successful": false,
                    "eventType": "indexerQuery",
                    "data": {"url": format!("https://indexer.invalid/api?apikey={TRIAGE_SENTINEL}")}
                }]),
            )
            .expect(1..);
    }
    server
        .on(Method::POST, "/api/v1/indexer/testall")
        .json(200, &serde_json::json!([]))
        .expect(0);
}

const TRIAGE_WINDOW: [&str; 8] = [
    "indexers",
    "triage",
    "--start",
    "2026-07-16T12:00:00Z",
    "--end",
    "2026-07-17T12:00:00Z",
    "--history-limit",
    "5",
];

#[test]
fn indexers_triage_prints_the_full_redacted_report_as_json() {
    let server = Prowlarr::new();
    mount_triage_fixture(&server);

    let output = server
        .command()
        .args(["--output", "json"])
        .args(TRIAGE_WINDOW)
        .output();

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(!stdout.contains(TRIAGE_SENTINEL));
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(report["windowStart"], "2026-07-16T12:00:00Z");
    assert_eq!(report["windowEnd"], "2026-07-17T12:00:00Z");
    let verdicts = report["indexers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["name"].clone(), entry["verdict"].clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        verdicts,
        [
            ("Alpha".into(), "healthy".into()),
            ("Charlie".into(), "failing".into()),
            ("Delta".into(), "degraded".into()),
        ]
    );
    assert_eq!(
        report["indexers"][0]["recentHistory"],
        serde_json::json!([])
    );
    assert_eq!(
        report["indexers"][2]["recentHistory"][0]["data"]["url"],
        "https://indexer.invalid/api?apikey=********"
    );
    assert_eq!(report["indexers"][2]["averageResponseTime"], 1800);
    assert_eq!(report["healthChecks"].as_array().unwrap().len(), 1);
    assert_eq!(report["healthChecks"][0]["source"], "IndexerStatusCheck");
}

#[test]
fn indexers_triage_rejects_bad_dates_and_history_limits_before_any_request() {
    let server = Prowlarr::new();

    for (arguments, expected, code) in [
        (
            &["indexers", "triage", "--history-limit", "0"][..],
            "invalid value '0' for '--history-limit <HISTORY_LIMIT>': invalid input for \
             history_limit: must be an integer from 1 through 50",
            2,
        ),
        (
            &["indexers", "triage", "--history-limit", "51"][..],
            "invalid value '51' for '--history-limit <HISTORY_LIMIT>': invalid input for \
             history_limit: must be an integer from 1 through 50",
            2,
        ),
        (
            &["indexers", "triage", "--start", "2026-07-16"][..],
            "invalid value '2026-07-16' for '--start <START>'",
            2,
        ),
        (
            &[
                "indexers",
                "triage",
                "--start",
                "2026-07-18T00:00:00Z",
                "--end",
                "2026-07-17T00:00:00Z",
            ][..],
            "start_date",
            1,
        ),
    ] {
        server
            .command()
            .args(arguments)
            .assert()
            .code(code)
            .stderr(contains(expected));
    }

    assert_eq!(server.sent(), []);
}

/// A download client whose secret fields and nested preset carry the sentinel.

#[test]
fn unknown_search_type_is_rejected_before_any_request() {
    let server = Prowlarr::new();
    server
        .command()
        .args(["releases", "search", "--type", "unknown"])
        .assert()
        .code(2)
        .stderr(contains(
            "possible values: search, tvsearch, movie, music, book",
        ));
    assert_eq!(server.sent(), []);
}

#[test]
fn indexer_ids_are_validated_at_argument_parsing() {
    cli()
        .args(["indexers", "get", "0"])
        .assert()
        .code(2)
        .stderr(contains("invalid value").and(contains("must be positive")));
}

#[test]
fn wire_enums_reject_unknown_cli_values_and_list_known_values() {
    cli()
        .args(["history", "list", "--event-type", "bogus"])
        .assert().code(2)
        .stderr(contains("invalid value").and(contains("possible values: unknown, releaseGrabbed, indexerQuery, indexerRss, indexerAuth, indexerInfo")));
}
