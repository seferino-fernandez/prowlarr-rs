//! Exercises the high-level history workflow.

use crate::common::{client_for, query};
use jiff::Timestamp;
use prowlarr_core::models::{
    HistoryEventFilter, HistoryEventType, HistoryId, HistoryLimit, IndexerId, Page, PageSize,
    SortDirection,
};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{HistoryQuery, Method};
use serde_json::json;

fn utc(value: &str) -> Result<Timestamp, jiff::Error> {
    value.parse()
}

/// Asserts `server` received exactly one bodyless GET of `path` with the
/// query pairs `expected`, in order.
fn assert_one_get(server: &InMemory, path: &str, expected: &[(&str, &str)]) {
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    for request in &requests {
        assert_eq!(request.method, Method::GET);
        assert_eq!(request.path, path);
        assert_eq!(query(request), expected);
        assert_eq!(request.body, PreparedBody::None);
    }
}

#[test]
fn constructing_history_handle_performs_no_io() {
    let server = InMemory::new();
    let client = client_for(&server);

    let _history = client.history();

    assert_eq!(server.requests(), [] as [PreparedRequest; 0]);
}

#[tokio::test]
async fn list_sends_every_filter_with_repeated_numeric_event_types_and_indexers() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/history",
        200,
        &json!({
            "page": 2,
            "pageSize": 50,
            "sortKey": "date",
            "sortDirection": "ascending",
            "totalRecords": 51,
            "records": [{
                "id": 41,
                "indexerId": 7,
                "date": "2026-07-01T12:00:00Z",
                "downloadId": "abc123",
                "successful": false,
                "eventType": "releaseGrabbed",
                "data": { "source": "Prowlarr" }
            }]
        }),
    );
    let history_query = HistoryQuery::default()
        .page(Page::new(2).unwrap())
        .page_size(PageSize::new(50).unwrap())
        .sort_direction(SortDirection::Ascending)
        .event_type(HistoryEventFilter::ReleaseGrabbed)
        .event_type(HistoryEventFilter::IndexerQuery)
        .successful(false)
        .download_id("abc123")
        .indexer(IndexerId::new(7).unwrap())
        .indexer(IndexerId::new(8).unwrap());

    let page = client_for(&server)
        .history()
        .list(history_query)
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/history",
        &[
            ("page", "2"),
            ("pageSize", "50"),
            ("sortDirection", "ascending"),
            ("eventType", "1"),
            ("eventType", "2"),
            ("successful", "false"),
            ("downloadId", "abc123"),
            ("indexerIds", "7"),
            ("indexerIds", "8"),
        ],
    );
    assert_eq!(page.total_records, Some(51));
    let records = page.records.unwrap();
    assert_eq!(records[0].id, Some(HistoryId::new(41).unwrap()));
    assert_eq!(
        records[0].event_type,
        Some(HistoryEventType::ReleaseGrabbed)
    );
    assert_eq!(records[0].date, Some(utc("2026-07-01T12:00:00Z").unwrap()));
}

#[tokio::test]
async fn default_list_query_sends_no_query_string() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/history",
        200,
        &json!({
            "page": 1,
            "pageSize": 10,
            "totalRecords": 0,
            "records": []
        }),
    );

    let page = client_for(&server)
        .history()
        .list(HistoryQuery::default())
        .await
        .unwrap();

    assert_one_get(&server, "/api/v1/history", &[]);
    assert_eq!(page.records, Some(Vec::new()));
}

#[tokio::test]
async fn since_sends_the_date_and_the_event_type_name() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/history/since",
        200,
        &json!([
            { "id": 3, "indexerId": 9, "eventType": "indexerRss", "successful": true }
        ]),
    );

    let records = client_for(&server)
        .history()
        .since(
            utc("2026-07-01T00:00:00Z").unwrap(),
            Some(HistoryEventFilter::IndexerRss),
        )
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/history/since",
        &[
            ("date", "2026-07-01T00:00:00+00:00"),
            ("eventType", "indexerRss"),
        ],
    );
    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].indexer_id,
        Some(IndexerId::new(9).unwrap().into())
    );
    assert_eq!(records[0].successful, Some(true));
}

#[tokio::test]
async fn since_without_an_event_type_sends_only_the_date() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/history/since", 200, &json!([]));

    let records = client_for(&server)
        .history()
        .since(utc("2026-07-01T10:30:00+02:00").unwrap(), None)
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/history/since",
        &[("date", "2026-07-01T08:30:00+00:00")],
    );
    assert_eq!(records, [] as [prowlarr_core::models::History; 0]);
}

#[tokio::test]
async fn since_page_sends_the_same_request_and_returns_that_slice() {
    let server = InMemory::new();
    let records: Vec<_> = (1..=5)
        .map(|id| json!({ "id": id, "indexerId": 9, "eventType": "indexerRss" }))
        .collect();
    server.respond_json(Method::GET, "/api/v1/history/since", 200, &json!(records));

    let page = client_for(&server)
        .history()
        .since_page(
            utc("2026-07-01T00:00:00Z").unwrap(),
            Some(HistoryEventFilter::IndexerRss),
            Page::new_const::<2>(),
            PageSize::new_const::<2>(),
        )
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/history/since",
        &[
            ("date", "2026-07-01T00:00:00+00:00"),
            ("eventType", "indexerRss"),
        ],
    );
    let ids: Vec<_> = page.records.iter().map(|record| record.id).collect();
    assert_eq!(ids, [3, 4].map(|id| Some(HistoryId::new(id).unwrap())));
    assert_eq!(page.total_records, 5);
}

#[tokio::test]
async fn for_indexer_sends_the_indexer_the_event_type_name_and_the_limit() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/history/indexer",
        200,
        &json!([
            { "id": 5, "indexerId": 7, "eventType": "indexerAuth", "successful": false }
        ]),
    );

    let records = client_for(&server)
        .history()
        .for_indexer(
            IndexerId::new(7).unwrap(),
            HistoryLimit::new(20).unwrap(),
            Some(HistoryEventFilter::IndexerAuth),
        )
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/history/indexer",
        &[
            ("indexerId", "7"),
            ("eventType", "indexerAuth"),
            ("limit", "20"),
        ],
    );
    assert_eq!(records[0].id, Some(HistoryId::new(5).unwrap()));
    assert_eq!(records[0].event_type, Some(HistoryEventType::IndexerAuth));
}

#[tokio::test]
async fn for_indexer_without_an_event_type_still_sends_the_limit() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/history/indexer", 200, &json!([]));

    let records = client_for(&server)
        .history()
        .for_indexer(
            IndexerId::new(7).unwrap(),
            HistoryLimit::new(1).unwrap(),
            None,
        )
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/history/indexer",
        &[("indexerId", "7"), ("limit", "1")],
    );
    assert_eq!(records, [] as [prowlarr_core::models::History; 0]);
}
