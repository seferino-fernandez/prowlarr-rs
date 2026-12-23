//! Exercises the high-level log workflow.

use crate::common::{client_for, query};
use prowlarr_core::error::TimeoutKind;
use prowlarr_core::models::{LogFileId, Page, PageSize, SortDirection};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Error, LogFileName, LogLevel, LogQuery, Method};
use serde_json::json;

/// Returns the one request `server` received.
fn only_request(server: &InMemory) -> PreparedRequest {
    let mut requests = server.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    requests.remove(0)
}

/// Asserts that `request` is a GET of `path` with no query or body, under
/// the `timeout` time limit.
fn assert_bare_get(request: &PreparedRequest, path: &str, timeout: TimeoutKind) {
    assert_eq!(request.method, Method::GET);
    assert_eq!(request.path, path);
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(request.body, PreparedBody::None);
    assert_eq!(request.timeout, timeout);
}

#[test]
fn constructing_logs_handle_performs_no_io() {
    let server = InMemory::new();
    let client = client_for(&server);

    let _logs = client.logs();

    assert_eq!(server.requests(), Vec::<PreparedRequest>::new());
}

#[tokio::test]
async fn logs_list_sends_every_query_field_in_wire_spelling() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/log",
        200,
        &json!({
            "page": 2,
            "pageSize": 50,
            "sortKey": "time",
            "sortDirection": "descending",
            "totalRecords": 51,
            "records": [{
                "id": 9,
                "time": "2026-10-19T18:00:00Z",
                "level": "warn",
                "logger": "IndexerFactory",
                "message": "Indexer unavailable"
            }]
        }),
    );
    let client = client_for(&server);

    let page = client
        .logs()
        .list(
            LogQuery::default()
                .page(Page::new(2).unwrap())
                .page_size(PageSize::new(50).unwrap())
                .sort_direction(SortDirection::Descending)
                .level(LogLevel::Warn),
        )
        .await
        .unwrap();

    let request = only_request(&server);
    assert_eq!(request.method, Method::GET);
    assert_eq!(request.path, "/api/v1/log");
    assert_eq!(
        query(&request),
        [
            ("page", "2"),
            ("pageSize", "50"),
            ("sortDirection", "descending"),
            ("level", "warn"),
        ]
    );
    assert_eq!(request.body, PreparedBody::None);
    assert_eq!(page.total_records, Some(51));
    let records = page.records.unwrap();
    assert_eq!(records[0].logger.clone().as_deref(), Some("IndexerFactory"));
    assert_eq!(records[0].level.clone().as_deref(), Some("warn"));
}

#[tokio::test]
async fn logs_list_without_filters_sends_no_query_and_accepts_an_empty_page() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/log",
        200,
        &json!({
            "page": 1,
            "pageSize": 10,
            "totalRecords": 0,
            "records": []
        }),
    );
    let client = client_for(&server);

    let page = client.logs().list(LogQuery::default()).await.unwrap();

    assert_bare_get(&only_request(&server), "/api/v1/log", TimeoutKind::Request);
    assert_eq!(page.total_records, Some(0));
    assert_eq!(page.records, Some(Vec::new()));
}

#[tokio::test]
async fn logs_files_lists_the_log_file_route() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/log/file",
        200,
        &json!([{
            "id": 1,
            "filename": "prowlarr.txt",
            "lastWriteTime": "2026-10-19T18:00:00Z",
            "contentsUrl": "/api/v1/log/file/prowlarr.txt",
            "downloadUrl": "/logfile/prowlarr.txt"
        }]),
    );
    let client = client_for(&server);

    let files = client.logs().files().await.unwrap();

    assert_bare_get(
        &only_request(&server),
        "/api/v1/log/file",
        TimeoutKind::Request,
    );
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].filename.clone().as_deref(), Some("prowlarr.txt"));
}

#[tokio::test]
async fn logs_file_returns_the_body_text_unchanged() {
    let body = "2026-10-19 18:00:00.0|Info|Bootstrap|Starting\n\
                2026-10-19 18:00:01.0|Warn|Http|GET http://user:hunter2@tracker.invalid/api\n";
    let server = InMemory::new();
    server.respond(Method::GET, "/api/v1/log/file/{filename}", 200, body);
    let client = client_for(&server);
    let filename = LogFileName::new("prowlarr.0.txt").unwrap();

    let text = client.logs().file(&filename).await.unwrap();

    assert_bare_get(
        &only_request(&server),
        "/api/v1/log/file/prowlarr.0.txt",
        TimeoutKind::Transfer,
    );
    assert_eq!(text, body);
}

#[test]
fn log_levels_display_exact_wire_values() {
    let values = [
        (LogLevel::Fatal, "fatal"),
        (LogLevel::Error, "error"),
        (LogLevel::Warn, "warn"),
        (LogLevel::Info, "info"),
        (LogLevel::Debug, "debug"),
        (LogLevel::Trace, "trace"),
    ];

    for (level, expected) in values {
        assert_eq!(level.to_string(), expected);
    }
}

#[tokio::test]
async fn update_log_files_list_decodes_collection() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/log/file/update",
        200,
        &json!([{
            "id": 2,
            "filename": "prowlarr.update.txt",
            "lastWriteTime": "2026-07-16T12:01:00Z",
            "contentsUrl": "/api/v1/log/file/update/prowlarr.update.txt",
            "downloadUrl": "/api/v1/log/file/update/prowlarr.update.txt"
        }]),
    );

    let files = client_for(&server).logs().update_files().await.unwrap();

    assert_bare_get(
        &only_request(&server),
        "/api/v1/log/file/update",
        TimeoutKind::Request,
    );
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].id, Some(LogFileId::new(2).unwrap()));
    assert_eq!(files[0].filename.as_deref(), Some("prowlarr.update.txt"));
}

#[tokio::test]
async fn update_log_file_get_reuses_validated_filename() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v1/log/file/update/{filename}",
        200,
        "2026-07-16 synthetic updater diagnostic apiKey=test-key\n",
    );
    let filename = LogFileName::new("prowlarr.update.txt").unwrap();

    let contents = client_for(&server)
        .logs()
        .update_file(&filename)
        .await
        .unwrap();

    assert_bare_get(
        &only_request(&server),
        "/api/v1/log/file/update/prowlarr.update.txt",
        TimeoutKind::Transfer,
    );
    assert_eq!(
        contents,
        "2026-07-16 synthetic updater diagnostic apiKey=test-key\n"
    );
}

#[test]
fn log_filename_accepts_ascii_txt_basename_grammar() {
    for value in ["prowlarr.0.txt", "prowlarr-update.txt", "A1.txt"] {
        let filename = LogFileName::new(value).unwrap();
        assert_eq!(filename.as_str(), value);
        assert_eq!(filename.to_string(), value);
    }
}

#[test]
fn log_filename_rejects_unsafe_values() {
    let invalid = [
        "",
        "prowlarr.log",
        "../prowlarr.txt",
        "dir/prowlarr.txt",
        "dir\\prowlarr.txt",
        "prowlarr..txt",
        "prowlarr-日志.txt",
    ];

    for value in invalid {
        let error = LogFileName::new(value).unwrap_err();
        assert!(matches!(
            error,
            Error::InvalidInput {
                field: "filename",
                ..
            }
        ));
    }
    for control in (0_u8..=31).chain(std::iter::once(127)) {
        let value = format!("prowlarr-{}.txt", char::from(control));
        assert!(
            LogFileName::new(value).is_err(),
            "expected ASCII control {control} to be rejected"
        );
    }
}
