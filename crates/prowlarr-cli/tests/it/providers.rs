//! Shared provider commands: body files, flags and
//! ids to requests, and every output format and exit status. The HTTP
//! contract the parameters produce is tested once, in the catalogue.

#![expect(
    clippy::expect_used,
    reason = "fixture construction must fail the test on error"
)]
#![expect(clippy::indexing_slicing, reason = "fixtures are known JSON objects")]

use predicates::prelude::PredicateBooleanExt as _;
use predicates::str::{contains, starts_with};
use prowlarr_core::Method;
use serde_json::{Value, json};

use crate::common::Prowlarr;

const SENTINEL: &str = "sentinel-provider-secret";

struct KindCase {
    command: &'static str,
    api_path: &'static str,
    body: fn(i32) -> Value,
    /// The CSV header of a list, as `snake_case` keys.
    columns: &'static [&'static str],
    /// The receipt key of the ids.
    ids_key: &'static str,
    validation_message: &'static str,
    bulk: bool,
}

const KINDS: &[KindCase] = &[
    KindCase {
        command: "indexers",
        api_path: "indexer",
        body: indexer,
        columns: &[
            "id",
            "name",
            "implementation",
            "enable",
            "protocol",
            "priority",
        ],
        ids_key: "indexerIds",
        validation_message: "indexer validation failed",
        bulk: true,
    },
    KindCase {
        command: "applications",
        api_path: "applications",
        body: application,
        columns: &["id", "name", "implementation", "sync_level"],
        ids_key: "applicationIds",
        validation_message: "application validation failed",
        bulk: true,
    },
    KindCase {
        command: "indexer-proxies",
        api_path: "indexerproxy",
        body: proxy,
        columns: &[
            "id",
            "name",
            "implementation",
            "on_health_issue",
            "include_health_warnings",
        ],
        ids_key: "indexerProxyIds",
        validation_message: "indexer-proxy validation failed",
        bulk: false,
    },
    KindCase {
        command: "download-clients",
        api_path: "downloadclient",
        body: download_client,
        columns: &[
            "id",
            "name",
            "implementation",
            "protocol",
            "enable",
            "priority",
        ],
        ids_key: "downloadClientIds",
        validation_message: "download-client validation failed",
        bulk: true,
    },
    KindCase {
        command: "notifications",
        api_path: "notification",
        body: notification,
        columns: &[
            "id",
            "name",
            "implementation",
            "on_grab",
            "on_health_issue",
            "on_health_restored",
            "on_application_update",
        ],
        ids_key: "notificationIds",
        validation_message: "notification validation failed",
        bulk: false,
    },
];

/// The receipt of `kind`'s `verb` on `ids`.
fn receipt(kind: &KindCase, verb: &str, ids: &[i64]) -> Value {
    let mut receipt = json!({
        "operation": format!("{}_{}", kind.command, verb).replace('-', "_"),
        "count": ids.len(),
        "queued": false,
    });
    receipt[kind.ids_key] = json!(ids);
    receipt
}

fn provider(id: i32, implementation: &str) -> Value {
    json!({
        "id": id, "name": "Alpha", "implementation": implementation,
        "implementationName": format!("{implementation} Name"),
        "configContract": format!("{implementation}Settings"),
        "futureSetting": {"preserved": true},
        "fields": [{"name": "apiKey", "privacy": "apiKey", "value": SENTINEL}],
        "presets": [{"name": "nested preset", "fields": [
            {"name": "password", "privacy": "password", "value": SENTINEL}
        ]}]
    })
}

fn indexer(id: i32) -> Value {
    let mut body = provider(id, "Newznab");
    body["enable"] = json!(true);
    body["protocol"] = json!("usenet");
    body["priority"] = json!(25);
    body
}

fn application(id: i32) -> Value {
    let mut body = provider(id, "Radarr");
    body["syncLevel"] = json!("fullSync");
    body
}

fn proxy(id: i32) -> Value {
    let mut body = provider(id, "Http");
    body["onHealthIssue"] = json!(true);
    body["includeHealthWarnings"] = json!(false);
    body
}

fn download_client(id: i32) -> Value {
    let mut body = provider(id, "Transmission");
    body["protocol"] = json!("torrent");
    body["enable"] = json!(true);
    body["priority"] = json!(25);
    body
}

fn notification(id: i32) -> Value {
    let mut body = provider(id, "Discord");
    for flag in [
        "onGrab",
        "onHealthIssue",
        "onHealthRestored",
        "onApplicationUpdate",
    ] {
        body[flag] = json!(true);
    }
    body
}

fn json_file(body: &Value) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().expect("create body file");
    serde_json::to_writer(&file, body).expect("write body");
    file
}

fn file_path(file: &tempfile::NamedTempFile) -> &str {
    file.path().to_str().expect("UTF-8 path")
}

fn route(kind: &KindCase, suffix: &str) -> String {
    format!("/api/v1/{}{suffix}", kind.api_path)
}

#[test]
fn providers_list_get_and_schema_use_exact_routes_and_keep_field_values() {
    for kind in KINDS {
        let server = Prowlarr::new();
        for (verb, suffix) in [("list", ""), ("get", "/7"), ("schema", "/schema")] {
            let body = (kind.body)(if verb == "schema" { 0 } else { 7 });
            let response = if verb == "get" { body } else { json!([body]) };
            server
                .on(Method::GET, &route(kind, suffix))
                .json(200, &response)
                .expect(if verb == "list" { 2 } else { 1 });
            let mut command = server.command();
            command.args(["--output", "json", kind.command, verb]);
            if verb == "get" {
                command.arg("7");
            }
            let assertion = command.assert().success();
            let output: Value =
                serde_json::from_slice(&assertion.get_output().stdout).expect("JSON output");
            let item = if verb == "get" { &output } else { &output[0] };
            assert_eq!(item["name"], "Alpha");
            assert_eq!(item["fields"][0]["value"], SENTINEL);
            assert_eq!(item["presets"][0]["fields"][0]["value"], SENTINEL);
            assertion.stderr(contains(SENTINEL).not());
        }
        // Check that the runner selects this kind's view as well as testing emit in isolation.
        let assertion = server
            .command()
            .args(["--output", "csv", kind.command, "list"])
            .assert()
            .success();
        let output = assertion.out;
        assert_eq!(output.lines().next(), Some(kind.columns.join(",").as_str()));
    }
}

#[test]
fn an_indexer_read_and_saved_back_sends_every_value_unchanged() {
    // Prowlarr stores a site's cookie as an ordinary field, so it returns the
    // real value and saves whatever comes back.
    let body = json!({
        "id": 7, "name": "Tracker", "implementation": "Cardigann",
        "fields": [
            {"name": "cookie", "privacy": "normal", "value": "uid=42; token=abc123; lang=en"},
            {"name": "baseUrl", "privacy": "normal", "value": "https://user:pass@tracker.invalid/"}
        ]
    });
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/indexer/7")
        .json(200, &body)
        .expect(1);
    server
        .on(Method::PUT, "/api/v1/indexer/7")
        .body_json(body.clone())
        .json(202, &body)
        .expect(1);

    let read = server
        .command()
        .args(["--output", "json", "indexers", "get", "7"])
        .output();
    assert!(read.status.success());

    server
        .command()
        .args(["--output", "json", "indexers", "update", "7", "-"])
        .write_stdin(String::from_utf8(read.stdout).expect("UTF-8 output"))
        .assert()
        .success();
}

#[test]
fn providers_create_and_update_read_body_files_in_both_force_save_modes() {
    for kind in KINDS {
        let body = (kind.body)(17);
        let file = json_file(&body);
        for (verb, http_method, suffix, force) in [
            ("create", Method::POST, "", false),
            ("create", Method::POST, "", true),
            ("update", Method::PUT, "/17", false),
            ("update", Method::PUT, "/17", true),
        ] {
            let server = Prowlarr::new();
            server
                .on(http_method, &route(kind, suffix))
                .json(200, &(kind.body)(17))
                .expect(1);
            let mut command = server.command();
            command.args(["--output", "csv", kind.command, verb]);
            if verb == "update" {
                command.arg("17");
            }
            command.arg(file_path(&file));
            if force {
                command.arg("--force-save");
            }
            let assertion = command.assert().success();
            let output = assertion.out.clone();
            let header = output.lines().next().unwrap_or_default();
            assert!(header.contains("fields.0.value"), "{output}");
            assert_eq!(output.lines().count(), 2, "{output}");
            assertion.stdout(contains("Alpha").and(contains(SENTINEL)));
        }
    }
}

#[test]
fn providers_delete_uses_the_exact_route_and_returns_a_receipt() {
    for kind in KINDS {
        let server = Prowlarr::new();
        server
            .on(Method::DELETE, &route(kind, "/7"))
            .empty(204)
            .expect(1);
        let assertion = server
            .command()
            .args(["--output", "json", kind.command, "delete", "7"])
            .assert()
            .success();
        let output: Value =
            serde_json::from_slice(&assertion.get_output().stdout).expect("receipt JSON");
        assert_eq!(output, receipt(kind, "delete", &[7]));
    }
}

#[test]
fn providers_test_fails_on_an_invalid_result_and_keeps_it_off_stderr() {
    for kind in KINDS {
        let body = (kind.body)(0);
        let file = json_file(&body);
        for force in [false, true] {
            let server = Prowlarr::new();
            server
        .on(Method::POST, &route(kind, "/test"))
        .json(400, &json!([{
                    "propertyName": "ApiKey", "errorMessage": format!("invalid credential {SENTINEL}"), "attemptedValue": SENTINEL
                }]))
        .expect(1);
            let mut command = server.command();
            command.args(["--output", "json", kind.command, "test", file_path(&file)]);
            if force {
                command.arg("--force-test");
            }
            command
                .assert()
                .code(3)
                .stdout(
                    contains("\"isValid\": false")
                        .and(contains(format!("invalid credential {SENTINEL}"))),
                )
                .stderr(contains(kind.validation_message).and(contains(SENTINEL).not()));
        }
    }
}

#[test]
fn providers_successful_tests_and_details_render_one_csv_card() {
    for kind in KINDS {
        let server = Prowlarr::new();
        let body = (kind.body)(7);
        let file = json_file(&body);
        server
            .on(Method::GET, &route(kind, "/7"))
            .json(200, &body)
            .expect(1);
        server
            .on(Method::POST, &route(kind, "/test"))
            .empty(200)
            .expect(1);
        server
            .on(Method::POST, &route(kind, "/testall"))
            .json(
                200,
                &json!([
                    {"id": 7, "isValid": true, "validationFailures": []}
                ]),
            )
            .expect(1);
        for (verb, header) in [
            ("get", "config_contract,"),
            ("test", "is_valid,validation_failures\n"),
            ("test-all", "0.id,0.is_valid,0.validation_failures\n"),
        ] {
            let mut command = server.command();
            command.args(["--output", "csv", kind.command, verb]);
            if verb == "get" {
                command.arg("7");
            }
            if verb == "test" {
                command.arg(file_path(&file));
            }
            let assertion = command.assert().success();
            let output = assertion.out.clone();
            assert!(output.starts_with(header), "{verb}: {output}");
            assert_eq!(output.lines().count(), 2, "{verb}: {output}");
            assertion.stderr(contains(SENTINEL).not());
        }
    }
}

#[test]
fn providers_test_all_fails_when_any_result_is_invalid() {
    for kind in KINDS {
        let server = Prowlarr::new();
        server
        .on(Method::POST, &route(kind, "/testall"))
        .json(400, &json!([
                {"id": 7, "isValid": true, "validationFailures": []},
                {"id": 8, "isValid": false, "validationFailures": [{"propertyName": "ApiKey", "errorMessage": SENTINEL}]}
            ]))
        .expect(1);
        server
            .command()
            .args(["--output", "json", kind.command, "test-all"])
            .assert()
            .code(3)
            .stdout(
                contains("\"isValid\": true")
                    .and(contains("\"isValid\": false"))
                    .and(contains(SENTINEL)),
            )
            .stderr(contains(kind.validation_message).and(contains(SENTINEL).not()));
    }
}

#[test]
fn providers_action_routes_the_exact_name_and_prints_the_result() {
    for kind in KINDS {
        let server = Prowlarr::new();
        let body = (kind.body)(41);
        let file = json_file(&body);
        server
            .on(Method::POST, &route(kind, "/action/getDevices"))
            .json(
                200,
                &json!({
                    "status": "reachable", "nested": {"token": SENTINEL},
                    "message": format!("credential {SENTINEL}")
                }),
            )
            .expect(1);
        server
            .command()
            .args([
                "--output",
                "csv",
                kind.command,
                "action",
                "getDevices",
                file_path(&file),
            ])
            .assert()
            .success()
            .stdout(
                starts_with("message,nested.token,status\n")
                    .and(contains("reachable"))
                    .and(contains(format!("credential {SENTINEL},{SENTINEL}"))),
            )
            .stderr(contains(SENTINEL).not());
    }
}

#[test]
fn providers_reject_non_positive_ids_before_any_request() {
    for kind in KINDS {
        let server = Prowlarr::new();
        for args in [["get", "0"], ["delete", "-1"]] {
            server
                .command()
                .arg(kind.command)
                .args(args)
                .assert()
                .code(2);
        }
        assert_eq!(server.sent(), []);
    }
}

#[test]
fn providers_reject_malformed_bodies_before_any_request_without_echoing_them() {
    for kind in KINDS {
        let server = Prowlarr::new();
        let file = json_file(&json!({"id": SENTINEL, "apiKey": SENTINEL}));
        for verb in ["create", "update", "test", "action"] {
            let mut command = server.command();
            command.args([kind.command, verb]);
            if verb == "update" {
                command.arg("7");
            }
            if verb == "action" {
                command.arg("getDevices");
            }
            command
                .arg(file_path(&file))
                .assert()
                .code(1)
                .stdout(contains(SENTINEL).not())
                .stderr(contains("parsing JSON").and(contains(SENTINEL).not()));
        }
        assert_eq!(server.sent(), []);
    }
}

#[test]
fn bulk_providers_use_exact_routes_and_print_the_answer() {
    for kind in KINDS {
        let server = Prowlarr::new();
        if !kind.bulk {
            for verb in ["bulk-edit", "bulk-delete"] {
                server
                    .command()
                    .args([kind.command, verb, "body.json"])
                    .assert()
                    .code(2);
            }
            assert_eq!(server.sent(), []);
            continue;
        }
        let body = json!({"ids": [7, 8], "tags": [3], "applyTags": "add"});
        let file = json_file(&body);
        for (verb, http_method) in [("bulk-edit", Method::PUT), ("bulk-delete", Method::DELETE)] {
            let sent = server.sent().len();
            server
                .command()
                .args([kind.command, verb, "-"])
                .write_stdin(r#"{"ids": [7], "enabled": false}"#)
                .assert()
                .code(1)
                .stderr(contains(
                    "parsing JSON from stdin: unknown field `enabled`; expected one of `ids`",
                ));
            assert_eq!(server.sent().len(), sent, "{verb} sent a refused body");
            let mock = server.on(http_method, &route(kind, "/bulk"));
            let expected = if verb == "bulk-edit" {
                let updated = json!([(kind.body)(7), (kind.body)(8)]);
                mock.json(202, &updated).expect(1);
                updated
            } else {
                mock.empty(200).expect(1);
                receipt(kind, verb, &[7, 8])
            };
            let assertion = server
                .command()
                .args(["--output", "json", kind.command, verb, file_path(&file)])
                .assert()
                .success();
            let output: Value =
                serde_json::from_slice(&assertion.get_output().stdout).expect("JSON output");
            assert_eq!(output, expected);
        }
    }
}
