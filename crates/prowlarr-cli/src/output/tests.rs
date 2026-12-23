use prowlarr_catalog::view::Column;
use prowlarr_core::redact::Redacted;
use serde_json::{Value, json};

use super::{Output, OutputFormat, TableWidth, View, emit};
use prowlarr_catalog::cli::Outcome;
use prowlarr_catalog::{Receipt, views as rows};
use prowlarr_core::models::{Indexer, PrivacyLevel, ProviderField};

const SENTINEL: &str = "sentinel-provider-secret";

/// Renders at `width` with colour stripped, as a non-colour stream would.
fn rendered_at(output: &Output, format: OutputFormat, width: TableWidth) -> String {
    let mut bytes = Vec::new();
    let mut stream = anstream::AutoStream::never(&mut bytes);
    emit(&mut stream, format, width, output).expect("emit succeeds");
    String::from_utf8(bytes).expect("output is UTF-8")
}

fn rendered(output: &Output, format: OutputFormat) -> String {
    rendered_at(output, format, TableWidth::Unbounded)
}

fn output(value: &Value, view: View) -> Output {
    Output::new(Redacted::new(value).expect("redaction succeeds"), view)
}

const NAME_COLUMN: View = View::Columns {
    columns: &[Column::new("name", "Name")],
};

#[test]
fn csv_quotes_carriage_returns_commas_quotes_and_newlines() {
    let names = json!([
        {"name": "a\rb"},
        {"name": "a,b"},
        {"name": "a\"b"},
        {"name": "a\nb"},
        {"name": "plain"},
    ]);

    assert_eq!(
        rendered(&output(&names, NAME_COLUMN), OutputFormat::Csv),
        "name\n\"a\rb\"\n\"a,b\"\n\"a\"\"b\"\n\"a\nb\"\nplain\n"
    );
}

#[test]
fn csv_headers_are_the_snake_case_json_keys() {
    const VIEW: View = View::Columns {
        columns: &[
            Column::new("indexerId", "Indexer ID"),
            Column::new("configContract", "ConfigContract"),
        ],
    };
    let csv = rendered(&output(&json!([]), VIEW), OutputFormat::Csv);

    assert_eq!(csv, "indexer_id,config_contract\n");
}

#[test]
fn a_long_cell_is_truncated_to_the_terminal_column_budget() {
    let long = "x".repeat(200);
    let table = rendered_at(
        &output(&json!([{"name": long}]), NAME_COLUMN),
        OutputFormat::Table,
        TableWidth::Terminal(80),
    );

    for line in table.lines() {
        assert!(line.chars().count() <= 80, "line wider than 80: {line:?}");
    }
    let row = table
        .lines()
        .find(|line| line.contains('x'))
        .expect("the data row is shown");
    assert!(row.trim_end_matches([' ', '|']).ends_with('…'), "{table}");
    assert_eq!(table.lines().filter(|line| line.contains('x')).count(), 1);
}

#[test]
fn an_unbounded_table_keeps_a_long_cell_whole_on_one_line() {
    let long = "x".repeat(200);
    let table = rendered_at(
        &output(
            &json!([{"name": format!("{long}\nsecond\r\nthird")}]),
            NAME_COLUMN,
        ),
        OutputFormat::Table,
        TableWidth::Unbounded,
    );

    let rows = table
        .lines()
        .filter(|line| line.contains('x'))
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1, "{table}");
    assert!(rows[0].contains(&format!("{long} second third")), "{table}");
    assert!(!table.contains('…'), "{table}");
}

#[test]
fn booleans_are_yes_and_no_in_tables_and_true_and_false_in_csv() {
    const VIEW: View = View::Columns {
        columns: &[Column::new("id", "ID"), Column::new("enable", "Enabled")],
    };
    let flags = output(
        &json!([{"id": 1, "enable": true}, {"id": 2, "enable": false}]),
        VIEW,
    );

    assert_eq!(
        rendered(&flags, OutputFormat::Table),
        "+----+---------+\n\
         | ID | Enabled |\n\
         +==============+\n\
         | 1  | Yes     |\n\
         |----+---------|\n\
         | 2  | No      |\n\
         +----+---------+\n"
    );
    assert_eq!(
        rendered(&flags, OutputFormat::Csv),
        "id,enable\n1,true\n2,false\n"
    );
}

#[test]
fn release_age_is_rounded_in_tables_and_exact_in_csv_and_json() {
    let releases = output(
        &json!([
            {"title": "old", "ageHours": 91_793.194_671_282_14},
            {"title": "new", "ageHours": 0.26},
            {"title": "unknown"},
        ]),
        rows::RELEASES,
    );
    let table = rendered(&releases, OutputFormat::Table);

    assert!(table.contains("| 91793.2 |"), "{table}");
    assert!(table.contains("| 0.3     |"), "{table}");
    assert_eq!(
        rendered(&releases, OutputFormat::Csv),
        "title,indexer_id,protocol,size,age_hours,seeders,guid\n\
         old,,,,91793.19467128214,,\n\
         new,,,,0.26,,\n\
         unknown,,,,,,\n"
    );
    let json = rendered(&releases, OutputFormat::Json);
    assert!(json.contains("\"ageHours\": 91793.19467128214"), "{json}");
}

#[test]
fn an_empty_list_shows_its_header_and_a_none_row() {
    let empty = output(&json!([]), rows::TAGS);

    assert_eq!(
        rendered(&empty, OutputFormat::Table),
        "+--------+-------+\n\
         | ID     | Label |\n\
         +================+\n\
         | (none) |       |\n\
         +--------+-------+\n"
    );
    assert_eq!(rendered(&empty, OutputFormat::Csv), "id,label\n");
}

#[test]
fn a_table_header_is_coloured_when_the_stream_keeps_colour() {
    let mut bytes = Vec::new();
    let mut stream = anstream::AutoStream::always(&mut bytes);
    emit(
        &mut stream,
        OutputFormat::Table,
        TableWidth::Unbounded,
        &output(&json!([{"name": "a"}]), NAME_COLUMN),
    )
    .expect("emit succeeds");
    let table = String::from_utf8(bytes).expect("output is UTF-8");

    let header = table.lines().nth(1).expect("a header line");
    assert!(header.contains("\x1b["), "{table:?}");
    let row = table.lines().nth(3).expect("a data line");
    assert!(!row.contains("\x1b["), "{table:?}");
}

#[test]
fn a_detail_card_flattens_nested_values_into_field_rows() {
    let resource = json!({
        "id": 7,
        "name": "Alpha",
        "enable": true,
        "tags": [1, 2],
        "settings": {"baseUrl": "https://example.invalid", "categories": [2000, 5000]},
        "fields": [{"name": "apiPath", "value": "/api"}],
        "empty": {},
    });
    let card = output(&resource, View::Detail);

    let table = rendered(&card, OutputFormat::Table);
    assert!(!table.contains('{'), "{table}");
    assert!(!table.contains('['), "{table}");
    for row in [
        "| Field ",
        "| id ",
        "| enable ",
        "| Yes ",
        "| 1, 2 ",
        "| settings.baseUrl ",
        "| settings.categories ",
        "| 2000, 5000 ",
        "| fields.0.name ",
        "| apiPath ",
    ] {
        assert!(table.contains(row), "lacks {row:?}\n{table}");
    }
    assert_eq!(
        rendered(&card, OutputFormat::Csv),
        "empty,enable,fields.0.name,fields.0.value,id,name,settings.base_url,settings.categories,tags\n\
         ,true,apiPath,/api,7,Alpha,https://example.invalid,\"2000, 5000\",\"1, 2\"\n"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&rendered(&card, OutputFormat::Json)).expect("JSON"),
        resource
    );
}

#[test]
fn a_receipt_renders_in_every_format() {
    let receipt = Output::new(
        Redacted::new(&Receipt::new(
            "download_clients_bulk_delete",
            "downloadClient",
            vec![7, 9],
        ))
        .expect("receipt redacts"),
        View::Receipt,
    );

    assert_eq!(
        rendered(&receipt, OutputFormat::Table),
        "+------------------------------+---------------------+-------+--------+\n\
         | Operation                    | Download Client IDs | Count | Queued |\n\
         +=====================================================================+\n\
         | download_clients_bulk_delete | 7, 9                | 2     | No     |\n\
         +------------------------------+---------------------+-------+--------+\n"
    );
    assert_eq!(
        rendered(&receipt, OutputFormat::Csv),
        "operation,download_client_ids,count,queued\ndownload_clients_bulk_delete,7;9,2,false\n"
    );
    assert_eq!(
        rendered(&receipt, OutputFormat::Json),
        "{\n  \"operation\": \"download_clients_bulk_delete\",\n  \"downloadClientIds\": [\n    7,\n    9\n  ],\n  \"count\": 2,\n  \"queued\": false\n}\n"
    );
    assert_eq!(receipt.outcome, Outcome::Success);
}

#[test]
fn a_queued_receipt_is_pending_with_a_follow_up() {
    let receipt = Output::new(
        Redacted::new(&Receipt::queued("commands_run", "command", vec![42]))
            .expect("receipt redacts"),
        View::Receipt,
    );

    assert_eq!(
        rendered(&receipt, OutputFormat::Csv),
        "operation,command_ids,count,queued\ncommands_run,42,1,true\n"
    );
    assert_eq!(
        receipt.outcome,
        Outcome::Pending("queued; check with prowlarr commands get 42".to_owned())
    );
}

#[test]
fn lines_support_table_and_json_but_not_csv() {
    assert!(OutputFormat::Table.supports(&View::Lines));
    assert!(OutputFormat::Json.supports(&View::Lines));
    assert!(!OutputFormat::Csv.supports(&View::Lines));
    for view in [View::Detail, View::Receipt, rows::TAGS, rows::STATUS] {
        for format in [OutputFormat::Table, OutputFormat::Json, OutputFormat::Csv] {
            assert!(format.supports(&view), "{view:?} rejects {format:?}");
        }
    }
}

#[test]
fn output_masks_provider_fields_and_sensitive_keys() {
    let data = serde_json::json!({
        "fields": [ProviderField {
            privacy: Some(PrivacyLevel::ApiKey),
            value: Some(serde_json::json!(SENTINEL)),
            ..ProviderField::default()
        }],
        "nested": { "secret": SENTINEL },
        "queryUrl": format!("https://example.invalid/release?apikey={SENTINEL}&name=visible#fragment"),
        "pathUrl": format!("https://example.invalid/passkey/{SENTINEL}/download?name=visible#fragment"),
    });

    let output = Output::new(
        Redacted::new(&data).expect("redaction succeeds"),
        View::Lines,
    );
    let json = rendered(&output, OutputFormat::Json);
    let value: Value = serde_json::from_str(&json).expect("emitted JSON decodes");

    assert_eq!(value["fields"][0]["value"], "********");
    assert_eq!(value["nested"]["secret"], "********");
    assert_eq!(
        value["queryUrl"],
        "https://example.invalid/release?apikey=********&name=visible#fragment"
    );
    assert_eq!(
        value["pathUrl"],
        "https://example.invalid/passkey/********/********?name=visible#fragment"
    );
}

#[test]
fn output_masks_unknown_top_level_credentials_kept_on_resources() {
    let indexer: Indexer = serde_json::from_value(serde_json::json!({
        "id": 4,
        "apiKey": SENTINEL,
        "futureIndexerSetting": "visible"
    }))
    .expect("indexer decodes");

    let output = Output::new(
        Redacted::new(&indexer).expect("redaction succeeds"),
        View::Lines,
    );
    let json = rendered(&output, OutputFormat::Json);
    let value: Value = serde_json::from_str(&json).expect("emitted JSON decodes");

    assert_eq!(value["apiKey"], "********");
    assert_eq!(value["futureIndexerSetting"], "visible");
    assert!(!value.to_string().contains(SENTINEL));
}

const INDEXER_SECRET: &str = "sentinel-indexer-secret";
const PROXY_SECRET: &str = "sentinel-proxy-secret";
const APPLICATION_SECRET: &str = "sentinel-application-secret";
const DOWNLOAD_CLIENT_SECRET: &str = "sentinel-download-client-secret";
const NOTIFICATION_SECRET: &str = "sentinel-notification-secret";
const HOST_SECRET: &str = "host-secret-sentinel";
const LOG_SECRET: &str = "hunter2-log-secret";
const TRIAGE_SECRET: &str = "sentinel-triage-secret";
const RELEASE_SECRET: &str = "sentinel-release-api-key";

/// Substrings a rendering must contain.
type Expected = &'static [&'static str];

/// A view rendered from one fixture: exact CSV, and table substrings.
struct Case {
    name: &'static str,
    view: View,
    fixture: Value,
    csv: String,
    table: &'static [&'static str],
    secret: Option<&'static str>,
}

impl Case {
    fn new(name: &'static str, view: View, fixture: Value, csv: &str) -> Self {
        Self {
            name,
            view,
            fixture,
            csv: csv.to_string(),
            table: &[],
            secret: None,
        }
    }

    fn table(self, table: &'static [&'static str]) -> Self {
        Self { table, ..self }
    }

    fn secret(self, secret: &'static str) -> Self {
        Self {
            secret: Some(secret),
            ..self
        }
    }
}

/// The column labels a table of `view` shows.
fn labels(view: &View) -> impl Iterator<Item = &'static str> {
    let (columns, headers): (&[Column], &[&str]) = match *view {
        View::Columns { columns } | View::Nested { columns, .. } => (columns, &[]),
        View::Rows { headers, .. } => (&[], headers),
        View::Detail | View::Fields { .. } | View::Receipt | View::Lines => (&[], &[]),
    };
    columns
        .iter()
        .map(Column::label)
        .chain(headers.iter().copied())
}

/// Asserts the exact CSV, then that the table shows every column label and
/// each listed cell, and that no format leaks the case's secret.
fn assert_cases(cases: Vec<Case>) {
    for case in cases {
        let name = case.name;
        let output = Output::new(
            Redacted::new(&case.fixture).expect("fixture redacts"),
            case.view,
        );
        let csv = rendered(&output, OutputFormat::Csv);
        assert_eq!(csv, case.csv, "{name}: CSV");
        let table = rendered(&output, OutputFormat::Table);
        for expected in labels(&case.view).chain(case.table.iter().copied()) {
            assert!(
                table.contains(expected),
                "{name}: table lacks {expected:?}\n{table}"
            );
        }
        if let Some(secret) = case.secret {
            let json = rendered(&output, OutputFormat::Json);
            for text in [&csv, &table, &json] {
                assert!(!text.contains(secret), "{name}: secret leaked\n{text}");
            }
        }
    }
}

fn indexer(id: i32, name: &str, implementation: &str) -> Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": format!("{implementation} Name"),
        "enable": true,
        "protocol": "usenet",
        "priority": 25,
        "fields": [{"name": "apiKey", "privacy": "apiKey", "value": INDEXER_SECRET}],
        "presets": [{
            "name": "nested preset",
            "fields": [{"name": "password", "privacy": "password", "value": INDEXER_SECRET}]
        }]
    })
}

fn proxy(id: i32, name: &str, implementation: &str) -> Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": format!("{implementation} Name"),
        "configContract": format!("{implementation}Settings"),
        "onHealthIssue": true,
        "includeHealthWarnings": false,
        "fields": [{"name": "apiKey", "privacy": "apiKey", "value": PROXY_SECRET}],
        "presets": [{
            "name": "nested preset",
            "fields": [{"name": "password", "privacy": "password", "value": PROXY_SECRET}]
        }]
    })
}

fn application(id: i32, name: &str, implementation: &str) -> Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": implementation,
        "configContract": format!("{implementation}Settings"),
        "syncLevel": "fullSync",
        "fields": [{"name": "apiKey", "privacy": "apiKey", "value": APPLICATION_SECRET}],
        "presets": [{
            "name": "nested preset",
            "fields": [{"name": "password", "privacy": "password", "value": APPLICATION_SECRET}]
        }]
    })
}

fn profile(id: i32, name: &str) -> Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "enableRss": true,
        "enableAutomaticSearch": false,
        "enableInteractiveSearch": true,
        "minimumSeeders": 6
    })
}

fn download_client(id: i32, name: &str) -> Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "implementation": "Sabnzbd",
        "implementationName": "SABnzbd",
        "configContract": "SabnzbdSettings",
        "infoLink": "https://wiki.servarr.com/prowlarr/supported#sabnzbd",
        "enable": true,
        "protocol": "usenet",
        "priority": 1,
        "supportsCategories": true,
        "tags": [],
        "fields": [
            {"name": "host", "value": "sabnzbd.invalid"},
            {"name": "port", "value": 8080},
            {"name": "apiKey", "privacy": "apiKey", "value": DOWNLOAD_CLIENT_SECRET},
            {"name": "password", "privacy": "password", "value": DOWNLOAD_CLIENT_SECRET}
        ],
        "presets": [{
            "name": "nested preset",
            "fields": [{"name": "password", "privacy": "password", "value": DOWNLOAD_CLIENT_SECRET}]
        }]
    })
}

fn notification(id: i32, name: &str) -> Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "implementation": "PushBullet",
        "implementationName": "Pushbullet",
        "configContract": "PushBulletSettings",
        "infoLink": "https://wiki.servarr.com/prowlarr/supported#pushbullet",
        "onGrab": true,
        "onHealthIssue": true,
        "onHealthRestored": false,
        "onApplicationUpdate": true,
        "supportsOnGrab": true,
        "supportsOnHealthIssue": true,
        "supportsOnHealthRestored": true,
        "supportsOnApplicationUpdate": true,
        "includeHealthWarnings": false,
        "tags": [],
        "fields": [
            {"name": "apiKey", "privacy": "apiKey", "value": NOTIFICATION_SECRET},
            {"name": "deviceIds", "value": ["ujpah72o0sjAoRtnM0jc"]},
            {"name": "channelTags", "value": []},
            {"name": "senderId", "value": ""}
        ],
        "presets": [{
            "name": "nested preset",
            "fields": [{"name": "apiKey", "privacy": "apiKey", "value": NOTIFICATION_SECRET}]
        }]
    })
}

fn release(guid: &str) -> Value {
    serde_json::json!({
        "guid": guid,
        "title": "Ubuntu 26.04 amd64",
        "indexerId": 7,
        "size": 1024,
        "protocol": "usenet",
        "downloadUrl": format!("https://indexer.invalid/download?apikey={RELEASE_SECRET}&release=ubuntu")
    })
}

fn command_record(name: &str, status: &str) -> Value {
    serde_json::json!({
        "id": 42,
        "name": name,
        "commandName": name,
        "status": status,
        "queued": "2026-10-19T18:00:00Z",
        "trigger": "manual"
    })
}

fn health_check() -> Value {
    serde_json::json!({
        "id": 7,
        "source": "IndexerStatusCheck",
        "type": "warning",
        "message": "One indexer is unavailable",
        "wikiUrl": "https://wiki.servarr.com/prowlarr/system"
    })
}

fn system_task() -> Value {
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

fn tag_detail() -> Value {
    serde_json::json!({
        "id": 1,
        "label": "movies",
        "notificationIds": [3],
        "indexerIds": [4, 9],
        "indexerProxyIds": [5],
        "applicationIds": [2]
    })
}

fn history_record(id: i32, event_type: &str, successful: bool) -> Value {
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

fn log_page() -> Value {
    serde_json::json!({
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
    })
}

fn triage_report() -> Value {
    let history = |indexer_id: i32| {
        serde_json::json!([{
            "data": {"url": format!("https://indexer.invalid/api?apikey={TRIAGE_SECRET}")},
            "date": "2026-07-17T11:00:00Z",
            "eventType": "indexerQuery",
            "id": 90,
            "indexerId": indexer_id,
            "successful": false
        }])
    };
    serde_json::json!({
        "evaluatedAt": "2026-11-01T01:33:30.955999348Z",
        "healthChecks": [{
            "message": "Indexers unavailable due to failures: Charlie",
            "source": "IndexerStatusCheck",
            "type": "warning",
            "wikiUrl": "https://wiki.servarr.com/prowlarr/system#indexers-are-unavailable-due-to-failures"
        }],
        "indexers": [
            {
                "averageResponseTime": 420,
                "disabledTill": null,
                "enabled": true,
                "failedGrabs": 0,
                "failedQueries": 0,
                "grabs": 2,
                "id": 1,
                "mostRecentFailure": null,
                "name": "Alpha",
                "queries": 12,
                "reasons": ["no failures recorded in the window"],
                "recentHistory": [],
                "verdict": "healthy"
            },
            {
                "averageResponseTime": null,
                "disabledTill": "2099-01-01T00:00:00Z",
                "enabled": true,
                "failedGrabs": null,
                "failedQueries": null,
                "grabs": null,
                "id": 3,
                "mostRecentFailure": "2026-07-17T11:30:00Z",
                "name": "Charlie",
                "queries": null,
                "reasons": ["in backoff until 2099-01-01T00:00:00Z"],
                "recentHistory": history(3),
                "verdict": "failing"
            },
            {
                "averageResponseTime": 1800,
                "disabledTill": null,
                "enabled": true,
                "failedGrabs": 1,
                "failedQueries": 3,
                "grabs": 1,
                "id": 4,
                "mostRecentFailure": null,
                "name": "Delta",
                "queries": 9,
                "reasons": ["3 failed queries in the window", "1 failed grab in the window"],
                "recentHistory": history(4),
                "verdict": "degraded"
            }
        ],
        "windowEnd": "2026-07-17T12:00:00Z",
        "windowStart": "2026-07-16T12:00:00Z"
    })
}

fn sync_check_report() -> Value {
    let valid = serde_json::json!({"isValid": true, "validationFailures": []});
    serde_json::json!({
        "applications": [
            {
                "eligibleIndexers": [
                    {"id": 10, "name": "Movies Tracker"},
                    {"id": 11, "name": "General Usenet"}
                ],
                "id": 1,
                "implementation": "Sonarr",
                "name": "Sonarr",
                "syncLevel": "fullSync",
                "tags": [],
                "test": valid
            },
            {
                "eligibleIndexers": [{"id": 10, "name": "Movies Tracker"}],
                "id": 2,
                "implementation": "Sonarr",
                "name": "Radarr",
                "syncLevel": "addOnly",
                "tags": [{"id": 7, "label": "movies"}],
                "test": valid
            },
            {
                "eligibleIndexers": [],
                "id": 3,
                "implementation": "Sonarr",
                "name": "Lidarr",
                "syncLevel": "disabled",
                "tags": [],
                "test": null
            }
        ],
        "sync": null,
        "unsyncedIndexers": []
    })
}

#[test]
fn indexer_proxy_and_application_column_views_render_one_row_per_item() {
    use serde_json::json;
    assert_cases(vec![
        Case::new(
            "INDEXERS",
            rows::INDEXERS,
            json!([
                indexer(7, "Alpha", "Newznab"),
                indexer(8, "Beta", "Cardigann")
            ]),
            "id,name,implementation,enable,protocol,priority\n\
             7,Alpha,Newznab,true,usenet,25\n\
             8,Beta,Cardigann,true,usenet,25\n",
        )
        .table(&["Alpha", "Cardigann"])
        .secret(INDEXER_SECRET),
        Case::new(
            "INDEXERS_STATUSES",
            rows::INDEXERS_STATUSES,
            json!([{
                "indexerId": 7,
                "disabledTill": "2026-07-18T00:00:00Z",
                "mostRecentFailure": "2026-07-17T12:00:00Z",
                "initialFailure": "2026-07-16T08:00:00Z"
            }]),
            "indexer_id,disabled_till,most_recent_failure,initial_failure\n\
             7,2026-07-18T00:00:00Z,2026-07-17T12:00:00Z,2026-07-16T08:00:00Z\n",
        )
        .table(&["2026-07-18T00:00:00Z"]),
        Case::new(
            "INDEXER_PROXIES",
            rows::INDEXER_PROXIES,
            json!([proxy(7, "Alpha", "Http"), proxy(8, "Beta", "FlareSolverr")]),
            "id,name,implementation,on_health_issue,include_health_warnings\n\
             7,Alpha,Http,true,false\n\
             8,Beta,FlareSolverr,true,false\n",
        )
        .table(&["Alpha", "FlareSolverr"])
        .secret(PROXY_SECRET),
        Case::new(
            "INDEXER_PROXIES_SCHEMAS",
            rows::INDEXER_PROXIES_SCHEMAS,
            json!([proxy(0, "Http", "Http")]),
            "name,implementation,config_contract\nHttp,Http,HttpSettings\n",
        )
        .table(&["HttpSettings"])
        .secret(PROXY_SECRET),
        Case::new(
            "APPLICATIONS",
            rows::APPLICATIONS,
            json!([
                application(7, "Alpha", "Sonarr"),
                application(8, "Beta", "Radarr")
            ]),
            "id,name,implementation,sync_level\n7,Alpha,Sonarr,fullSync\n8,Beta,Radarr,fullSync\n",
        )
        .table(&["Alpha", "fullSync"])
        .secret(APPLICATION_SECRET),
        Case::new(
            "APPLICATIONS_SCHEMAS",
            rows::APPLICATIONS_SCHEMAS,
            json!([
                application(0, "Sonarr", "Sonarr"),
                application(0, "Radarr", "Radarr")
            ]),
            "name,implementation,config_contract\n\
             Sonarr,Sonarr,SonarrSettings\n\
             Radarr,Radarr,RadarrSettings\n",
        )
        .table(&["SonarrSettings"])
        .secret(APPLICATION_SECRET),
    ]);
}

#[test]
fn profile_download_client_and_notification_column_views_render_one_row_per_item() {
    use serde_json::json;
    assert_cases(vec![
        Case::new(
            "APP_PROFILES",
            rows::APP_PROFILES,
            json!([profile(7, "Standard"), profile(8, "Search")]),
            "id,name,enable_rss,enable_automatic_search,enable_interactive_search,minimum_seeders\n\
             7,Standard,true,false,true,6\n\
             8,Search,true,false,true,6\n",
        )
        .table(&["Standard"]),
        Case::new(
            "DOWNLOAD_CLIENTS",
            rows::DOWNLOAD_CLIENTS,
            json!([download_client(4, "Alpha"), download_client(5, "Beta")]),
            "id,name,implementation,protocol,enable,priority\n\
             4,Alpha,Sabnzbd,usenet,true,1\n\
             5,Beta,Sabnzbd,usenet,true,1\n",
        )
        .table(&["Alpha", "Beta"])
        .secret(DOWNLOAD_CLIENT_SECRET),
        Case::new(
            "DOWNLOAD_CLIENTS_SCHEMAS",
            rows::DOWNLOAD_CLIENTS_SCHEMAS,
            json!([download_client(0, "SABnzbd")]),
            "name,implementation,protocol,config_contract\nSABnzbd,Sabnzbd,usenet,SabnzbdSettings\n",
        )
        .table(&["SabnzbdSettings"])
        .secret(DOWNLOAD_CLIENT_SECRET),
        Case::new(
            "NOTIFICATIONS",
            rows::NOTIFICATIONS,
            json!([notification(4, "Alpha"), notification(5, "Beta")]),
            "id,name,implementation,on_grab,on_health_issue,on_health_restored,on_application_update\n\
             4,Alpha,PushBullet,true,true,false,true\n\
             5,Beta,PushBullet,true,true,false,true\n",
        )
        .table(&["Alpha", "Beta"])
        .secret(NOTIFICATION_SECRET),
        Case::new(
            "NOTIFICATIONS_SCHEMAS",
            rows::NOTIFICATIONS_SCHEMAS,
            json!([notification(0, "Pushbullet")]),
            "name,implementation,config_contract\nPushbullet,PushBullet,PushBulletSettings\n",
        )
        .table(&["PushBulletSettings"])
        .secret(NOTIFICATION_SECRET),
    ]);
}

#[test]
fn release_health_command_and_log_file_column_views_render_one_row_per_item() {
    use serde_json::json;
    assert_cases(vec![
        Case::new(
            "RELEASES",
            rows::RELEASES,
            json!([release("search-result")]),
            "title,indexer_id,protocol,size,age_hours,seeders,guid\n\
             Ubuntu 26.04 amd64,7,usenet,1024,,,search-result\n",
        )
        .table(&["Ubuntu 26.04 amd64", "search-result"])
        .secret(RELEASE_SECRET),
        Case::new(
            "HEALTH",
            rows::HEALTH,
            json!([health_check()]),
            "source,message,wiki_url\n\
             IndexerStatusCheck,One indexer is unavailable,https://wiki.servarr.com/prowlarr/system\n",
        )
        .table(&["IndexerStatusCheck"]),
        Case::new(
            "COMMAND",
            rows::COMMAND,
            command_record("Backup", "queued"),
            "id,name,status,queued,started,ended,message\n42,Backup,queued,2026-10-19T18:00:00Z,,,\n",
        )
        .table(&["42", "Backup", "queued"]),
        Case::new(
            "LOG_FILES",
            rows::LOG_FILES,
            json!([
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
            "filename,last_write_time\n\
             prowlarr.txt,2026-10-19T18:00:00Z\n\
             prowlarr.0.txt,2026-10-18T18:00:00Z\n",
        )
        .table(&["prowlarr.0.txt"]),
    ]);
}

#[test]
fn tag_column_views_render_one_row_per_item_or_object() {
    use serde_json::json;
    assert_cases(vec![
        Case::new(
            "TAGS list",
            rows::TAGS,
            json!([{"id": 1, "label": "movies"}, {"id": 2, "label": "private"}]),
            "id,label\n1,movies\n2,private\n",
        )
        .table(&["movies", "private"]),
        Case::new(
            "TAGS get",
            rows::TAGS,
            json!({"id": 2, "label": "private"}),
            "id,label\n2,private\n",
        )
        .table(&["private"]),
        Case::new(
            "TAG_DETAILS list",
            rows::TAG_DETAILS,
            json!([{
                "id": 1,
                "label": "movies",
                "notificationIds": [],
                "indexerIds": [4, 9],
                "indexerProxyIds": null,
                "applicationIds": [2]
            }]),
            "id,label,indexer_ids,application_ids,indexer_proxy_ids,notification_ids\n1,movies,\"4,9\",2,,\n",
        )
        .table(&["4,9"]),
        Case::new(
            "TAG_DETAILS get",
            rows::TAG_DETAILS,
            tag_detail(),
            "id,label,indexer_ids,application_ids,indexer_proxy_ids,notification_ids\n1,movies,\"4,9\",2,5,3\n",
        )
        .table(&["movies", "4,9"]),
    ]);
}

#[test]
fn system_column_views_render_one_row_per_item_or_object() {
    use serde_json::json;
    assert_cases(vec![
        Case::new(
            "TASK_COLUMNS list",
            View::Columns {
                columns: &rows::TASK_COLUMNS,
            },
            json!([system_task()]),
            "id,name,task_name,interval,last_execution,next_execution,last_duration\n\
             3,Check Health,CheckHealth,360,2026-10-21T06:00:00Z,2026-10-21T12:00:00Z,00:00:01.5000000\n",
        )
        .table(&["CheckHealth", "2026-10-21T12:00:00Z"]),
        Case::new(
            "TASK_COLUMNS get",
            View::Columns {
                columns: &rows::TASK_COLUMNS,
            },
            system_task(),
            "id,name,task_name,interval,last_execution,next_execution,last_duration\n\
             3,Check Health,CheckHealth,360,2026-10-21T06:00:00Z,2026-10-21T12:00:00Z,00:00:01.5000000\n",
        )
        .table(&["CheckHealth"]),
        Case::new(
            "UPDATE_COLUMNS",
            View::Columns {
                columns: &rows::UPDATE_COLUMNS,
            },
            json!([{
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
            "version,branch,release_date,installed,installable,latest\n\
             2.1.0.5200,master,2026-10-15T00:00:00Z,false,false,true\n",
        )
        .table(&["2.1.0.5200"]),
        Case::new(
            "PING_COLUMNS",
            View::Columns {
                columns: &rows::PING_COLUMNS,
            },
            json!({"status": "OK"}),
            "status\nOK\n",
        )
        .table(&["+--------+\n| Status |\n+========+\n| OK     |\n+--------+\n"]),
        Case::new(
            "BACKUP_COLUMNS",
            View::Columns {
                columns: &rows::BACKUP_COLUMNS,
            },
            json!([{
                "id": 12,
                "name": "prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
                "path": "/backup/scheduled/prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
                "type": "scheduled",
                "size": 524_288,
                "time": "2026-10-20T00:00:00Z"
            }]),
            "id,name,type,size,time\n\
             12,prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip,scheduled,524288,2026-10-20T00:00:00Z\n",
        )
        .table(&["scheduled"]),
    ]);
}

#[test]
fn nested_views_render_one_row_per_item_of_the_wrapped_array() {
    use serde_json::json;
    let history_csv = "id,date,indexer_id,event_type,successful,download_id\n";
    assert_cases(vec![
        Case::new(
            "HISTORY page",
            rows::HISTORY,
            json!({
                "page": 2,
                "pageSize": 25,
                "sortKey": "date",
                "sortDirection": "descending",
                "totalRecords": 26,
                "records": [history_record(41, "releaseGrabbed", true)]
            }),
            &format!("{history_csv}41,2026-07-01T12:00:00Z,7,releaseGrabbed,true,abc123\n"),
        )
        .table(&["releaseGrabbed", "2026-07-01T12:00:00Z"]),
        Case::new(
            "HISTORY array",
            rows::HISTORY,
            json!([
                history_record(3, "indexerRss", false),
                history_record(5, "indexerQuery", true)
            ]),
            &format!(
                "{history_csv}3,2026-07-01T12:00:00Z,7,indexerRss,false,abc123\n\
                 5,2026-07-01T12:00:00Z,7,indexerQuery,true,abc123\n"
            ),
        )
        .table(&["indexerRss", "indexerQuery"]),
        Case::new(
            "LOGS",
            rows::LOGS,
            log_page(),
            "time,level,logger,message\n\
             2026-10-19T18:00:00Z,error,HttpClient,GET http://operator:********@tracker.invalid/api failed\n",
        )
        .table(&["HttpClient", "operator:********@tracker.invalid"])
        .secret(LOG_SECRET),
        Case::new(
            "INDEXERS_TRIAGE",
            rows::INDEXERS_TRIAGE,
            triage_report(),
            "id,name,verdict,reasons,failed_queries,failed_grabs,disabled_till\n\
             1,Alpha,healthy,no failures recorded in the window,0,0,\n\
             3,Charlie,failing,in backoff until 2099-01-01T00:00:00Z,,,2099-01-01T00:00:00Z\n\
             4,Delta,degraded,3 failed queries in the window; 1 failed grab in the window,3,1,\n",
        )
        .table(&["healthy", "degraded", "failing"])
        .secret(TRIAGE_SECRET),
    ]);
}

#[test]
fn row_function_views_render_their_custom_rows() {
    use serde_json::json;
    assert_cases(vec![
        Case::new(
            "INDEXERS_CATEGORIES",
            rows::INDEXERS_CATEGORIES,
            json!([{
                "id": 2000,
                "name": "Movies",
                "description": "Movie releases",
                "subCategories": [{
                    "id": 2010,
                    "name": "Movies/Foreign",
                    "description": "Foreign-language movies",
                    "subCategories": [{
                        "id": 2015,
                        "name": "Movies/Foreign/Asian",
                        "description": "Asian movies"
                    }]
                }]
            }]),
            "id,name,description\n\
             2000,Movies,Movie releases\n\
             2010,Movies/Foreign,Foreign-language movies\n\
             2015,Movies/Foreign/Asian,Asian movies\n",
        )
        .table(&["Movies/Foreign/Asian"]),
        Case::new(
            "APPLICATIONS_SYNC_CHECK",
            rows::APPLICATIONS_SYNC_CHECK,
            sync_check_report(),
            "name,sync_level,test,tags,eligible_indexers\n\
             Sonarr,fullSync,valid,,2\n\
             Radarr,addOnly,valid,movies,1\n\
             Lidarr,disabled,not tested,,0\n",
        )
        .table(&["not tested", "movies"]),
    ]);
}

/// A system status record with every field the status view shows.
fn status_fixture() -> Value {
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

/// A host config whose every secret field holds [`HOST_SECRET`].
fn host_config_fixture() -> Value {
    serde_json::json!({
        "id": 1,
        "port": 9696,
        "username": "admin",
        "password": HOST_SECRET,
        "passwordConfirmation": HOST_SECRET,
        "apiKey": HOST_SECRET,
        "sslCertPassword": HOST_SECRET,
        "proxyUsername": "proxy-user",
        "proxyPassword": HOST_SECRET,
        "allowedHosts": "prowlarr.example.invalid",
        "trustedNetworks": "10.0.0.0/8"
    })
}

#[test]
fn field_views_render_labelled_rows_and_one_wire_key_csv_row() {
    let cases: [(&str, View, Value, Expected, Expected); 2] = [
        (
            "STATUS_FIELDS",
            View::Fields {
                fields: &rows::STATUS_FIELDS,
            },
            status_fixture(),
            &[
                "Field",
                "App Name",
                "Prowlarr Test",
                "Package Update Mechanism Message",
            ],
            &[
                "app_name,instance_name,version,build_time",
                "package_version,package_author,package_update_mechanism",
                "Prowlarr,Prowlarr Test,2.0.0",
            ],
        ),
        (
            "HOST_CONFIG_FIELDS",
            View::Fields {
                fields: &rows::HOST_CONFIG_FIELDS,
            },
            host_config_fixture(),
            &[
                "Field",
                "Proxy Password",
                "admin",
                "proxy-user",
                "prowlarr.example.invalid",
                "10.0.0.0/8",
                "********",
            ],
            &[
                "id,bind_address,port",
                "allowed_hosts,trusted_networks",
                "admin,********,********",
                "proxy-user,********",
                "prowlarr.example.invalid,10.0.0.0/8",
            ],
        ),
    ];
    for (name, view, fixture, table, csv) in cases {
        let output = Output::new(Redacted::new(&fixture).expect("fixture redacts"), view);
        for (format, expected) in [(OutputFormat::Table, table), (OutputFormat::Csv, csv)] {
            let text = rendered(&output, format);
            for needle in expected {
                assert!(text.contains(needle), "{name}: lacks {needle:?}\n{text}");
            }
            assert!(!text.contains(HOST_SECRET), "{name}: secret leaked\n{text}");
        }
    }
}

/// Indexer statistics whose host URL carries [`INDEXER_SECRET`].
fn indexer_stats_fixture() -> Value {
    serde_json::json!({
        "id": 9,
        "indexers": [{
            "indexerId": 7,
            "indexerName": "Alpha",
            "numberOfQueries": 12,
            "numberOfGrabs": 3
        }],
        "userAgents": [{"userAgent": "Prowlarr/Test", "numberOfQueries": 12}],
        "hosts": [{
            "host": format!("https://indexer.invalid/api?apikey={INDEXER_SECRET}"),
            "numberOfQueries": 12
        }]
    })
}

/// A notification action result carrying [`NOTIFICATION_SECRET`].
fn notification_action_fixture() -> Value {
    serde_json::json!({
        "options": [{"id": "ujpah72o0sjAoRtnM0jc", "name": "Pixel 8"}],
        "nested": {"token": NOTIFICATION_SECRET},
        "url": format!("https://api.pushbullet.com/v2/devices?apikey={NOTIFICATION_SECRET}")
    })
}

#[test]
fn detail_views_render_redacted_cards_in_table_and_csv() {
    let detail = |_resource: &'static str| View::Detail;
    let cases: [(&str, View, Value, Expected, &str); 6] = [
        (
            "download client",
            detail("Download client"),
            download_client(4, "Alpha"),
            &["Alpha", "nested preset", "********"],
            DOWNLOAD_CLIENT_SECRET,
        ),
        (
            "notification",
            detail("Notification"),
            notification(4, "Alpha"),
            &["Alpha", "nested preset", "********"],
            NOTIFICATION_SECRET,
        ),
        (
            "application",
            detail("Application"),
            application(7, "Alpha", "Sonarr"),
            &["Alpha", "nested preset", "********"],
            APPLICATION_SECRET,
        ),
        (
            "app profile",
            detail("AppProfile"),
            profile(7, "Standard"),
            &["Standard", "minimum"],
            APPLICATION_SECRET,
        ),
        (
            "notification action",
            detail("Notification"),
            notification_action_fixture(),
            &["Pixel 8", "apikey=********"],
            NOTIFICATION_SECRET,
        ),
        (
            "indexer stats",
            View::Detail,
            indexer_stats_fixture(),
            &["indexers.0.indexer", "Alpha", "apikey=********"],
            INDEXER_SECRET,
        ),
    ];
    for (name, view, fixture, expected, secret) in cases {
        let output = Output::new(Redacted::new(&fixture).expect("fixture redacts"), view);
        for format in [OutputFormat::Table, OutputFormat::Csv] {
            let text = rendered(&output, format);
            for needle in expected {
                assert!(text.contains(needle), "{name}: lacks {needle:?}\n{text}");
            }
            assert!(!text.contains(secret), "{name}: secret leaked\n{text}");
        }
    }
}

#[test]
fn lines_view_prints_each_line_redacted_on_its_own() {
    let cases = [
        (
            "prowlarr.0.txt",
            format!(
                "2026-10-19 18:00:00.0|Info|Bootstrap|Starting Prowlarr\n\
                 2026-10-19 18:00:01.0|Warn|HttpClient|GET https://operator:{LOG_SECRET}@tracker.invalid/api\n"
            ),
            "2026-10-19 18:00:00.0|Info|Bootstrap|Starting Prowlarr\n\
             2026-10-19 18:00:01.0|Warn|HttpClient|GET https://operator:********@tracker.invalid/api\n",
        ),
        (
            "prowlarr.txt",
            "a|Debug|Api|[GET] /api/v1/system/status?apikey=(removed): 200.OK (3 ms)\n\
             b|Info|Bootstrap|Second line\n\
             c|Info|Bootstrap|Third line\n"
                .to_string(),
            "a|Debug|Api|[GET] /api/v1/system/status?apikey=******** 200.OK (3 ms)\n\
             b|Info|Bootstrap|Second line\n\
             c|Info|Bootstrap|Third line\n",
        ),
        (
            "prowlarr.1.txt",
            "x|see ?x=1\ny|GET /api/v1/indexer?apikey=SECRET3&t=1\n".to_string(),
            "x|see ?x=1\ny|GET /api/v1/indexer?apikey=********&t=1\n",
        ),
    ];
    for (filename, body, expected) in cases {
        let file =
            serde_json::json!({"filename": filename, "lines": body.lines().collect::<Vec<_>>()});
        let output = Output::new(Redacted::new(&file).expect("fixture redacts"), View::Lines);
        assert_eq!(
            rendered(&output, OutputFormat::Table),
            expected,
            "{filename}"
        );
    }
}

#[test]
fn list_cell_joins_array_items_with_its_separator() {
    let ids = Column::list("indexerIds", "Indexers", ",");
    let reasons = Column::list("reasons", "Reasons", "; ");
    let detail = tag_detail();
    let triage = triage_report();
    let delta = triage
        .get("indexers")
        .and_then(|indexers| indexers.get(2))
        .expect("triage fixture has Delta");
    let empty = serde_json::json!({"indexerIds": [], "reasons": null});

    assert_eq!(ids.cell(&detail), "4,9");
    assert_eq!(
        reasons.cell(delta),
        "3 failed queries in the window; 1 failed grab in the window"
    );
    assert_eq!(ids.cell(&empty), "", "empty array");
    assert_eq!(reasons.cell(&empty), "", "null");
    assert_eq!(ids.cell(&serde_json::json!({})), "", "missing key");
}

#[test]
fn nested_view_reads_the_wrapped_array_or_a_bare_array_and_nothing_else() {
    use prowlarr_core::models::{HistoryPage, LogPage};
    const VIEW: View = View::Nested {
        key: "records",
        columns: &[Column::new("id", "ID")],
    };
    let csv = |data: Redacted<Value>| rendered(&Output::new(data, VIEW), OutputFormat::Csv);
    let page = Redacted::new(&serde_json::json!({"page": 1, "records": [{"id": 4}, {"id": 5}]}));
    let bare = Redacted::new(&serde_json::json!([{"id": 6}]));
    let history_without_records = Redacted::new(&HistoryPage {
        page: Some(1),
        ..HistoryPage::default()
    });
    let logs_without_records = Redacted::new(&LogPage::default());

    assert_eq!(csv(page.expect("redacts")), "id\n4\n5\n");
    assert_eq!(csv(bare.expect("redacts")), "id\n6\n");
    assert_eq!(
        csv(history_without_records.expect("redacts").erase()),
        "id\n"
    );
    assert_eq!(csv(logs_without_records.expect("redacts").erase()), "id\n");
}

#[test]
fn an_empty_detail_card_shows_a_none_row() {
    let table = rendered(&output(&json!({}), View::Detail), OutputFormat::Table);

    assert!(table.contains("| (none) |"), "{table}");
}
