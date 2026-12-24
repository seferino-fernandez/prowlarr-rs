//! Exercises high-level indexer workflows.

use crate::common::{client_for, query};
use jiff::Timestamp;
use prowlarr_core::models::{
    CategoryId, DownloadProtocol, IndexerCategory, IndexerId, IndexerProxy, IndexerStats,
    IndexerStatus, IndexerStatusId, TagId,
};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Error, IndexerStatisticsQuery, Method};
use serde_json::{Value, json};

#[expect(clippy::unwrap_used, reason = "fixture identifiers are positive")]
fn proxy_body(id: Option<i32>) -> IndexerProxy {
    IndexerProxy {
        id: id.map(|id| prowlarr_core::models::IndexerProxyId::new(id).unwrap()),
        name: Some("FlareSolverr".to_string()),
        implementation: Some("FlareSolverr".to_string()),
        tags: Some(vec![TagId::new(2).unwrap(), TagId::new(3).unwrap()]),
        on_health_issue: Some(true),
        ..IndexerProxy::default()
    }
}

fn proxy_json(id: Option<i32>) -> Value {
    match id {
        Some(id) => json!({
            "id": id,
            "name": "FlareSolverr",
            "implementation": "FlareSolverr",
            "tags": [2, 3],
            "onHealthIssue": true
        }),
        None => json!({
            "name": "FlareSolverr",
            "implementation": "FlareSolverr",
            "tags": [2, 3],
            "onHealthIssue": true
        }),
    }
}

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

#[tokio::test]
async fn statistics_serializes_every_filter_in_caller_order() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/indexerstats", 200, &json!({}));
    let statistics_query = IndexerStatisticsQuery::default()
        .start_date(utc("2026-07-01T00:00:00Z").unwrap())
        .end_date(utc("2026-07-15T00:00:00Z").unwrap())
        .indexer(IndexerId::new(7).unwrap())
        .indexer(IndexerId::new(8).unwrap())
        .protocol(DownloadProtocol::Usenet)
        .protocol(DownloadProtocol::Torrent)
        .tag(TagId::new(2).unwrap())
        .tag(TagId::new(3).unwrap());

    let result = client_for(&server)
        .indexers()
        .statistics(statistics_query)
        .await
        .unwrap();

    assert_one_get(
        &server,
        "/api/v1/indexerstats",
        &[
            ("startDate", "2026-07-01T00:00:00+00:00"),
            ("endDate", "2026-07-15T00:00:00+00:00"),
            ("indexers", "7,8"),
            ("protocols", "usenet,torrent"),
            ("tags", "2,3"),
        ],
    );
    assert_eq!(result, IndexerStats::default());
}

#[tokio::test]
async fn statistics_rejects_reversed_dates_before_io() {
    let server = InMemory::new();
    let statistics_query = IndexerStatisticsQuery::default()
        .start_date(utc("2026-07-15T00:00:00Z").unwrap())
        .end_date(utc("2026-07-01T00:00:00Z").unwrap());

    let error = client_for(&server)
        .indexers()
        .statistics(statistics_query)
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        Error::InvalidInput {
            field: "start_date",
            ..
        }
    ));
    assert_eq!(server.requests(), [] as [PreparedRequest; 0]);
}

#[tokio::test]
async fn default_statistics_query_sends_no_query_string() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/indexerstats", 200, &json!({}));

    let result = client_for(&server)
        .indexers()
        .statistics(IndexerStatisticsQuery::default())
        .await
        .unwrap();

    assert_one_get(&server, "/api/v1/indexerstats", &[]);
    assert_eq!(result, IndexerStats::default());
}

#[tokio::test]
async fn indexers_status_reads_runtime_status() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/indexerstatus",
        200,
        &json!([{"id": 1, "indexerId": 7}]),
    );

    let result = client_for(&server).indexers().status().await.unwrap();

    assert_one_get(&server, "/api/v1/indexerstatus", &[]);
    assert_eq!(
        result,
        vec![IndexerStatus {
            id: Some(IndexerStatusId::new(1).unwrap()),
            indexer_id: Some(IndexerId::new(7).unwrap().into()),
            ..IndexerStatus::default()
        }]
    );
}

#[tokio::test]
async fn indexers_default_categories_reads_the_category_tree() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/indexer/categories",
        200,
        &json!([{"id": 2000, "name": "Movies"}]),
    );

    let result = client_for(&server)
        .indexers()
        .default_categories()
        .await
        .unwrap();

    assert_one_get(&server, "/api/v1/indexer/categories", &[]);
    assert_eq!(
        result,
        vec![IndexerCategory {
            id: Some(CategoryId::new(2000).unwrap()),
            name: Some("Movies".to_string()),
            ..IndexerCategory::default()
        }]
    );
}

#[tokio::test]
async fn proxies_list_is_reached_only_through_indexers() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/indexerproxy",
        200,
        &json!([proxy_json(Some(4))]),
    );

    let result = client_for(&server)
        .indexers()
        .proxies()
        .list()
        .await
        .unwrap();

    assert_one_get(&server, "/api/v1/indexerproxy", &[]);
    assert_eq!(result, vec![proxy_body(Some(4))]);
}
