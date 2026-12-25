//! One snapshot per leaf command: its exit code and output in table, CSV and
//! JSON, once with Prowlarr answering every request with a populated body and
//! once with the empty body of the same JSON type (`[]`, `{}`, or nothing).
//!
//! Each run is a heading, standard output, an end marker, then standard error.
//! The marker keeps trailing newlines and spaces visible. A run that matches
//! an earlier one names it instead of repeating it.

#![expect(
    clippy::indexing_slicing,
    reason = "the bodies are JSON objects built here"
)]

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use prowlarr_core::Method;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::common::{Prowlarr, Run, fixture, spawn, unreachable_url};
use crate::structure::leaves;

const FORMATS: [&str; 3] = ["table", "csv", "json"];
const MARKER: &str = "---END---";

/// Output above this many bytes, such as a completion script, is pinned by
/// its size and digest instead of its text.
const LARGE_OUTPUT: usize = 64 * 1024;

/// The body Prowlarr answers one request with.
#[derive(Clone)]
enum Body {
    Json(Value),
    Text(&'static str),
    Nothing,
}

impl Body {
    /// The empty body of the same type.
    fn emptied(&self) -> Self {
        match self {
            Self::Json(Value::Array(_)) => Self::Json(json!([])),
            Self::Json(_) => Self::Json(json!({})),
            Self::Text(_) => Self::Text(""),
            Self::Nothing => Self::Nothing,
        }
    }
}

/// One request a leaf sends and the populated answer it gets.
struct Reply {
    method: Method,
    path: String,
    status: u16,
    body: Body,
}

fn reply(method: Method, path: impl Into<String>, status: u16, body: Body) -> Reply {
    Reply {
        method,
        path: path.into(),
        status,
        body,
    }
}

fn get(path: impl Into<String>, body: Value) -> Reply {
    reply(Method::GET, path, 200, Body::Json(body))
}

/// One leaf command line and the answers to its requests.
struct Case {
    leaf: String,
    args: Vec<String>,
    stdin: String,
    replies: Vec<Reply>,
}

fn case(leaf: impl Into<String>, extra: &[&str], replies: Vec<Reply>) -> Case {
    let leaf = leaf.into();
    let args = leaf
        .split(' ')
        .chain(extra.iter().copied())
        .map(str::to_owned)
        .collect();
    Case {
        leaf,
        args,
        stdin: String::new(),
        replies,
    }
}

impl Case {
    /// Reads the JSON `stdin` from standard input, given as the `-` source.
    fn stdin(mut self, stdin: &Value) -> Self {
        self.args.push("-".to_owned());
        self.stdin = stdin.to_string();
        self
    }

    fn name(&self) -> String {
        format!("leaf_{}", self.leaf.replace([' ', '-'], "_"))
    }

    /// Runs the leaf in `format` against a Prowlarr answering each reply with
    /// its populated or emptied body.
    fn run(&self, format: &str, populated: bool) -> Run {
        let server = Prowlarr::new();
        for reply in &self.replies {
            let body = if populated {
                reply.body.clone()
            } else {
                reply.body.emptied()
            };
            let mock = server.on(reply.method.clone(), &reply.path);
            drop(match body {
                Body::Json(value) => mock.json(reply.status, &value),
                Body::Text(text) => mock.text(reply.status, text),
                Body::Nothing => mock.empty(reply.status),
            });
        }
        server
            .command()
            .args(["--output", format])
            .args(self.args.iter().map(OsString::from))
            .write_stdin(self.stdin.clone())
            .assert()
    }
}

/// `text` with the triage report's evaluation time, which is the wall clock
/// at the run, replaced by `[now]`.
fn without_clock(text: &str) -> String {
    const KEY: &str = "\"evaluatedAt\": \"";
    let Some(start) = text.find(KEY).map(|at| at.saturating_add(KEY.len())) else {
        return text.to_owned();
    };
    let rest = text.get(start..).unwrap_or_default();
    let end = rest
        .find('"')
        .map_or(text.len(), |at| start.saturating_add(at));
    format!(
        "{}[now]{}",
        text.get(..start).unwrap_or_default(),
        text.get(end..).unwrap_or_default()
    )
}

/// `text`, or its size and digest when it is too large to read in review.
fn pinned(text: &str) -> String {
    if text.len() <= LARGE_OUTPUT {
        return text.to_owned();
    }
    let digest = Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .concat();
    format!("<{} bytes, sha256 {digest}>\n", text.len())
}

/// Whether `text` holds a carriage return that is not inside a quoted CSV
/// field. Only CSV may carry one, and only quoted.
fn has_bare_carriage_return(text: &str, csv: bool) -> bool {
    let mut quoted = false;
    for character in text.chars() {
        match character {
            '"' if csv => quoted = !quoted,
            '\r' if !quoted => return true,
            _ => {}
        }
    }
    false
}

/// The number `code` exits with, which [`ExitCode`] does not give back.
fn number(code: ExitCode) -> Option<u8> {
    (0..=u8::MAX).find(|number| ExitCode::from(*number) == code)
}

#[test]
fn every_leaf_renders_each_format_empty_and_populated() {
    let mut carriage_returns = Vec::new();
    for case in cases() {
        let mut sections = Vec::new();
        let mut seen: Vec<(String, String)> = Vec::new();
        for (state, populated) in [("empty", false), ("populated", true)] {
            for format in FORMATS {
                let label = format!("{state} {format}");
                let run = case.run(format, populated);
                let out = without_clock(&run.out);
                if has_bare_carriage_return(&out, format == "csv")
                    || has_bare_carriage_return(&run.err, false)
                {
                    carriage_returns.push(format!("{} {label}", case.leaf));
                }
                let result = format!(
                    "exit {}\n{}{MARKER}\n{}",
                    number(run.code).map_or("unknown".to_owned(), |code| code.to_string()),
                    pinned(&out),
                    run.err
                );
                if let Some((earlier, _)) = seen.iter().find(|(_, other)| *other == result) {
                    sections.push(format!("=== {label}: same as {earlier}\n"));
                } else {
                    sections.push(format!("=== {label}: {result}"));
                    seen.push((label, result));
                }
            }
        }
        insta::assert_snapshot!(case.name(), sections.concat());
    }
    assert!(
        carriage_returns.is_empty(),
        "output with a bare carriage return: {carriage_returns:?}"
    );
}

#[test]
fn every_leaf_has_one_render_case() {
    let cases = cases();
    let covered = cases
        .iter()
        .map(|case| case.leaf.clone())
        .collect::<BTreeSet<_>>();
    assert_eq!(covered.len(), cases.len(), "a leaf has two cases");
    assert_eq!(covered, leaves());
}

#[test]
fn there_is_one_snapshot_per_leaf() {
    let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/it/snapshots");
    let snapshots = std::fs::read_dir(directory)
        .expect("the snapshot directory exists")
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("it__render__leaf_"))
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|extension| extension == "snap")
        })
        .count();
    assert_eq!(snapshots, leaves().len());
}

#[test]
fn a_bare_carriage_return_is_found_outside_quoted_csv_fields_only() {
    assert!(!has_bare_carriage_return("name\n\"a\r\nb\"\n", true));
    assert!(has_bare_carriage_return("name\na\r\nb\n", true));
    assert!(has_bare_carriage_return("\"a\r\nb\"", false));
}

/// The real binary, with only the variables it is given and the time zone
/// pinned to UTC, renders a failure to reach Prowlarr.
#[test]
fn the_binary_reports_an_unreachable_prowlarr() {
    let output = spawn()
        .env("TZ", "UTC")
        .env(
            "PROWLARR_CONFIG",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/empty-config.toml"
            ),
        )
        .env("PROWLARR_BASE_URL", unreachable_url())
        .env("PROWLARR_API_KEY", "test-key")
        .args(["--output", "table", "system", "status"])
        .output()
        .expect("the binary runs");
    let out = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    let err = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    insta::assert_snapshot!(
        "spawned_system_status_unreachable",
        format!("{out}{MARKER}\n{err}")
    );
}

fn provider(implementation: &str, id: i32) -> Value {
    json!({
        "id": id,
        "name": format!("{implementation} {id}"),
        "implementation": implementation,
        "implementationName": implementation,
        "configContract": format!("{implementation}Settings"),
        "enable": true,
        "priority": 25,
        "tags": [1],
        "fields": [
            {"name": "host", "value": "localhost", "privacy": "normal"},
            {"name": "apiKey", "value": "secret-value", "privacy": "apiKey"}
        ]
    })
}

fn release(guid: &str) -> Value {
    let mut release = fixture("release");
    release["guid"] = json!(guid);
    release
}

fn command() -> Value {
    json!({
        "id": 12, "name": "CheckHealth", "commandName": "Check Health",
        "status": "completed", "result": "successful", "priority": "normal",
        "trigger": "manual", "queued": "2026-07-15T19:20:30Z",
        "started": "2026-07-15T19:20:31Z", "ended": "2026-07-15T19:20:35Z",
        "duration": "00:00:04", "message": "Completed"
    })
}

fn tag_details() -> Value {
    json!({
        "id": 1, "label": "movies", "notificationIds": [3], "indexerIds": [4, 9],
        "indexerProxyIds": [], "applicationIds": [2]
    })
}

fn task() -> Value {
    json!({
        "id": 3, "name": "Backup", "taskName": "Backup", "interval": 10080,
        "lastExecution": "2026-07-14T03:00:00Z", "lastStartTime": "2026-07-14T03:00:00Z",
        "nextExecution": "2026-07-21T03:00:00Z", "lastDuration": "00:00:12"
    })
}

fn history_record() -> Value {
    fixture("history_page")["records"][0].clone()
}

fn cases() -> Vec<Case> {
    [
        system_cases(),
        tag_and_command_cases(),
        provider_cases("indexers", "/api/v1/indexer", &fixture("indexer"), true),
        provider_cases(
            "applications",
            "/api/v1/applications",
            &fixture("application"),
            true,
        ),
        provider_cases(
            "download-clients",
            "/api/v1/downloadclient",
            &provider("QBittorrent", 2),
            true,
        ),
        provider_cases(
            "indexer-proxies",
            "/api/v1/indexerproxy",
            &provider("FlareSolverr", 5),
            false,
        ),
        provider_cases(
            "notifications",
            "/api/v1/notification",
            &provider("Webhook", 3),
            false,
        ),
        indexer_cases(),
        application_cases(),
        app_profile_cases(),
        release_cases(),
        record_cases(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn system_status() -> Value {
    json!({
        "appName": "Prowlarr", "instanceName": "Prowlarr", "version": "2.0.0.5094",
        "buildTime": "2026-07-01T10:00:00Z", "isDebug": false, "isProduction": true,
        "isAdmin": false, "isUserInteractive": false, "startupPath": "/app/prowlarr/bin",
        "appData": "/config", "osName": "ubuntu", "osVersion": "24.04", "isDocker": true,
        "mode": "console", "branch": "master", "authentication": "forms",
        "databaseType": "sqLite", "databaseVersion": "3.45.1", "urlBase": "",
        "runtimeVersion": "8.0.12", "runtimeName": ".NET", "startTime": "2026-07-15T08:00:00Z"
    })
}

fn host_config() -> Value {
    json!({
        "id": 1, "bindAddress": "*", "port": 9696, "sslPort": 6969, "enableSsl": false,
        "launchBrowser": true, "authenticationMethod": "forms",
        "authenticationRequired": "enabled", "analyticsEnabled": false, "username": "admin",
        "password": "hunter2", "logLevel": "info", "consoleLogLevel": "", "branch": "master",
        "apiKey": "0123456789abcdef0123456789abcdef", "sslCertPath": "", "sslCertPassword": "",
        "urlBase": "", "instanceName": "Prowlarr", "updateAutomatically": false,
        "updateMechanism": "docker", "proxyEnabled": false, "proxyType": "http",
        "proxyHostname": "", "proxyPort": 8080, "proxyUsername": "", "proxyPassword": "",
        "proxyBypassLocalAddresses": true, "certificateValidation": "enabled",
        "backupFolder": "Backups", "backupInterval": 7, "backupRetention": 28,
        "historyCleanupDays": 365
    })
}

fn system_cases() -> Vec<Case> {
    let health = json!([
        {"source": "IndexerStatusCheck", "type": "warning", "message": "Indexers unavailable: Example", "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable-due-to-failures"},
        {"source": "UpdateCheck", "type": "notice", "message": "New update is available"}
    ]);
    let backups = json!([
        {"id": 1, "name": "prowlarr_backup_v2.0.0_2026.07.14_03.00.00.zip", "path": "/backup/scheduled/prowlarr_backup.zip", "type": "scheduled", "size": 1_048_576, "time": "2026-07-14T03:00:00Z"}
    ]);
    let updates = json!([
        {"version": "2.0.1.5101", "branch": "master", "releaseDate": "2026-07-16T00:00:00Z", "fileName": "Prowlarr.master.2.0.1.5101.linux-core-x64.tar.gz", "url": "https://prowlarr.servarr.com/v1/update/master/updatefile", "installed": false, "installable": true, "latest": true, "changes": {"new": ["Faster searches"], "fixed": ["Indexer paging"]}, "hash": "abc123"}
    ]);
    vec![
        case(
            "status",
            &[],
            vec![get("/api/v1/system/status", system_status())],
        ),
        case(
            "system status",
            &[],
            vec![get("/api/v1/system/status", system_status())],
        ),
        case(
            "system ping",
            &[],
            vec![get("/ping", json!({"status": "OK"}))],
        ),
        case(
            "system restart",
            &[],
            vec![reply(
                Method::POST,
                "/api/v1/system/restart",
                200,
                Body::Json(json!({"restarting": true})),
            )],
        ),
        case(
            "system shutdown",
            &[],
            vec![reply(
                Method::POST,
                "/api/v1/system/shutdown",
                200,
                Body::Json(json!({"shuttingDown": true})),
            )],
        ),
        case(
            "health-checks list",
            &[],
            vec![get("/api/v1/health", health)],
        ),
        case(
            "settings get",
            &["host"],
            vec![get("/api/v1/config/host", host_config())],
        ),
        case(
            "backups list",
            &[],
            vec![get("/api/v1/system/backup", backups)],
        ),
        case("updates list", &[], vec![get("/api/v1/update", updates)]),
        case(
            "tasks list",
            &[],
            vec![get("/api/v1/system/task", json!([task()]))],
        ),
        case(
            "tasks get",
            &["3"],
            vec![get("/api/v1/system/task/3", task())],
        ),
    ]
}

/// Tags, commands, and the leaves that send no request.
fn tag_and_command_cases() -> Vec<Case> {
    vec![
        case(
            "tags list",
            &[],
            vec![get(
                "/api/v1/tag",
                json!([{"id": 1, "label": "movies"}, {"id": 2, "label": "line\r\nbreak"}]),
            )],
        ),
        case(
            "tags get",
            &["1"],
            vec![get("/api/v1/tag/1", json!({"id": 1, "label": "movies"}))],
        ),
        case(
            "tag-details list",
            &[],
            vec![get("/api/v1/tag/detail", json!([tag_details()]))],
        ),
        case(
            "tag-details get",
            &["1"],
            vec![get("/api/v1/tag/detail/1", tag_details())],
        ),
        case(
            "commands get",
            &["12"],
            vec![get("/api/v1/command/12", command())],
        ),
        case(
            "commands run",
            &["check-health"],
            vec![reply(
                Method::POST,
                "/api/v1/command",
                201,
                Body::Json(command()),
            )],
        ),
        case("completions", &["nushell"], Vec::new()),
        case(
            "man",
            &[concat!(env!("CARGO_TARGET_TMPDIR"), "/render-man")],
            Vec::new(),
        ),
    ]
}

/// The leaves every provider family has, and the bulk leaves when `bulk`.
fn provider_cases(group: &str, route: &str, item: &Value, bulk: bool) -> Vec<Case> {
    let leaf = |verb: &str| format!("{group} {verb}");
    let at = |suffix: &str| format!("{route}{suffix}");
    let id = item["id"].to_string();
    let item_path = at(&format!("/{id}"));
    let test_all = json!([
        {"id": item["id"], "isValid": true, "validationFailures": []},
        {"id": 99, "isValid": false, "validationFailures": [{"propertyName": "BaseUrl", "errorMessage": "Unable to connect", "severity": "error"}]}
    ]);
    let mut cases = vec![
        case(leaf("list"), &[], vec![get(route, json!([item]))]),
        case(
            leaf("get"),
            &[id.as_str()],
            vec![get(&item_path, item.clone())],
        ),
        case(leaf("schema"), &[], vec![get(at("/schema"), json!([item]))]),
        case(
            leaf("create"),
            &[],
            vec![reply(Method::POST, route, 201, Body::Json(item.clone()))],
        )
        .stdin(item),
        case(
            leaf("update"),
            &[id.as_str()],
            vec![reply(
                Method::PUT,
                &item_path,
                202,
                Body::Json(item.clone()),
            )],
        )
        .stdin(item),
        case(
            leaf("delete"),
            &[id.as_str()],
            vec![reply(Method::DELETE, &item_path, 200, Body::Nothing)],
        ),
        case(
            leaf("test"),
            &[],
            vec![reply(Method::POST, at("/test"), 200, Body::Nothing)],
        )
        .stdin(item),
        case(
            leaf("test-all"),
            &[],
            vec![reply(
                Method::POST,
                at("/testall"),
                200,
                Body::Json(test_all),
            )],
        ),
        case(
            leaf("action"),
            &["checkCapabilities"],
            vec![reply(
                Method::POST,
                at("/action/checkCapabilities"),
                200,
                Body::Json(json!({"options": [{"value": 1, "name": "Movies"}]})),
            )],
        )
        .stdin(item),
    ];
    if bulk {
        cases.extend(bulk_cases(group, route, item));
    }
    cases
}

/// The bulk leaves of a provider family.
fn bulk_cases(group: &str, route: &str, item: &Value) -> Vec<Case> {
    let mut second = item.clone();
    second["id"] = json!(item["id"].as_i64().unwrap_or(1).saturating_add(1));
    vec![
        case(
            format!("{group} bulk-edit"),
            &[],
            vec![reply(
                Method::PUT,
                format!("{route}/bulk"),
                202,
                Body::Json(json!([item, second])),
            )],
        )
        .stdin(&json!({"ids": [item["id"], second["id"]], "tags": [2], "applyTags": "add"})),
        case(
            format!("{group} bulk-delete"),
            &[],
            vec![reply(
                Method::DELETE,
                format!("{route}/bulk"),
                200,
                Body::Nothing,
            )],
        )
        .stdin(&json!({"ids": [item["id"], second["id"]]})),
    ]
}

fn indexer_cases() -> Vec<Case> {
    let status = json!([{
        "id": 1, "indexerId": 4, "disabledTill": "2026-07-18T00:00:00Z",
        "mostRecentFailure": "2026-07-17T11:00:00Z", "initialFailure": "2026-07-17T09:00:00Z"
    }]);
    let categories = json!([{
        "id": 2000, "name": "Movies", "description": "Films",
        "subCategories": [{"id": 2040, "name": "Movies/HD", "subCategories": []}]
    }]);
    vec![
        case(
            "indexers status",
            &[],
            vec![get("/api/v1/indexerstatus", status.clone())],
        ),
        case(
            "indexers categories",
            &[],
            vec![get("/api/v1/indexer/categories", categories)],
        ),
        case(
            "indexers stats",
            &[],
            vec![get("/api/v1/indexerstats", fixture("indexer_stats"))],
        ),
        case(
            "indexers triage",
            &["--end", "2026-07-17T12:00:00Z", "--history-limit", "3"],
            vec![
                get("/api/v1/indexer", json!([fixture("indexer")])),
                get("/api/v1/indexerstatus", status),
                get(
                    "/api/v1/health",
                    json!([{"source": "IndexerStatusCheck", "type": "warning", "message": "Indexers unavailable: Example Indexer"}]),
                ),
                get("/api/v1/indexerstats", fixture("indexer_stats")),
                get("/api/v1/history/indexer", json!([history_record()])),
            ],
        ),
    ]
}

fn application_cases() -> Vec<Case> {
    vec![case(
        "applications sync-check",
        &[],
        vec![
            get("/api/v1/applications", json!([fixture("application")])),
            get("/api/v1/indexer", json!([fixture("indexer")])),
            get(
                "/api/v1/tag/detail",
                json!([{"id": 1, "label": "movies", "indexerIds": [4], "applicationIds": [3], "notificationIds": [], "indexerProxyIds": []}]),
            ),
            reply(
                Method::POST,
                "/api/v1/applications/testall",
                200,
                Body::Json(json!([{"id": 3, "isValid": true, "validationFailures": []}])),
            ),
        ],
    )]
}

fn app_profile_cases() -> Vec<Case> {
    let profile = json!({
        "id": 1, "name": "Standard", "enableRss": true, "enableAutomaticSearch": true,
        "enableInteractiveSearch": true, "minimumSeeders": 1
    });
    vec![
        case(
            "app-profiles list",
            &[],
            vec![get("/api/v1/appprofile", json!([profile]))],
        ),
        case(
            "app-profiles get",
            &["1"],
            vec![get("/api/v1/appprofile/1", profile.clone())],
        ),
        case(
            "app-profiles schema",
            &[],
            vec![get("/api/v1/appprofile/schema", profile.clone())],
        ),
        case(
            "app-profiles create",
            &[],
            vec![reply(
                Method::POST,
                "/api/v1/appprofile",
                201,
                Body::Json(profile.clone()),
            )],
        )
        .stdin(&profile),
        case(
            "app-profiles update",
            &["1"],
            vec![reply(
                Method::PUT,
                "/api/v1/appprofile/1",
                202,
                Body::Json(profile.clone()),
            )],
        )
        .stdin(&profile),
        case(
            "app-profiles delete",
            &["1"],
            vec![reply(
                Method::DELETE,
                "/api/v1/appprofile/1",
                200,
                Body::Nothing,
            )],
        ),
    ]
}

fn release_cases() -> Vec<Case> {
    vec![
        case(
            "releases search",
            &["--query", "ubuntu"],
            vec![get(
                "/api/v1/search",
                json!([release("one"), release("two")]),
            )],
        ),
        case(
            "releases grab",
            &[],
            vec![reply(
                Method::POST,
                "/api/v1/search",
                200,
                Body::Json(release("one")),
            )],
        )
        .stdin(&release("one")),
        case(
            "releases bulk-grab",
            &[],
            vec![reply(
                Method::POST,
                "/api/v1/search/bulk",
                200,
                Body::Json(json!([release("one"), release("two")])),
            )],
        )
        .stdin(&json!([release("one"), release("two")])),
    ]
}

fn record_cases() -> Vec<Case> {
    let log_page = json!({
        "page": 1, "pageSize": 50, "sortKey": "time", "sortDirection": "descending",
        "totalRecords": 2,
        "records": [
            {"id": 2, "time": "2026-07-15T19:20:30Z", "level": "warn", "logger": "IndexerStatusCheck", "message": "Indexers unavailable"},
            {"id": 1, "time": "2026-07-15T19:20:00Z", "level": "info", "logger": "Bootstrap", "message": "Starting Prowlarr", "exception": "System.Exception: boom", "exceptionType": "System.Exception"}
        ]
    });
    let log_files = json!([
        {"id": 1, "filename": "prowlarr.txt", "lastWriteTime": "2026-07-15T19:20:30Z", "contentsUrl": "/api/v1/log/file/prowlarr.txt", "downloadUrl": "/logfile/prowlarr.txt"}
    ]);
    vec![
        case(
            "history list",
            &[],
            vec![get("/api/v1/history", fixture("history_page"))],
        ),
        case(
            "history since",
            &["--date", "2026-07-15T00:00:00Z"],
            vec![get("/api/v1/history/since", json!([history_record()]))],
        ),
        case(
            "history indexer",
            &["4"],
            vec![get("/api/v1/history/indexer", json!([history_record()]))],
        ),
        case("logs list", &[], vec![get("/api/v1/log", log_page)]),
        case(
            "log-files list",
            &[],
            vec![get("/api/v1/log/file", log_files)],
        ),
        case(
            "log-files get",
            &["prowlarr.txt"],
            vec![reply(
                Method::GET,
                "/api/v1/log/file/prowlarr.txt",
                200,
                Body::Text(
                    "2026-07-15 19:20:30.0|Info|Bootstrap|Starting Prowlarr\n2026-07-15 19:20:31.0|Warn|Auth|apikey=0123456789abcdef rejected\n",
                ),
            )],
        ),
    ]
}
