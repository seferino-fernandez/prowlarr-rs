//! Exercises the high-level release-search workflow.

use crate::common::{client_for, json_body, query};
use prowlarr_core::models::{CategoryId, IndexerId, Release};
use prowlarr_core::testing::InMemory;
use prowlarr_core::{Method, SearchQuery};
use serde_json::json;

#[expect(clippy::unwrap_used, reason = "fixture identifiers are positive")]
fn release_body(guid: &str) -> Release {
    Release {
        guid: Some(guid.to_string()),
        title: Some("Ubuntu 26.04 amd64".to_string()),
        indexer_id: Some(IndexerId::new(7).unwrap().into()),
        ..Release::default()
    }
}

fn release_json(guid: &str) -> serde_json::Value {
    json!({
        "guid": guid,
        "title": "Ubuntu 26.04 amd64",
        "indexerId": 7
    })
}

#[tokio::test]
async fn search_handle_serializes_filters_in_caller_order() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/search",
        200,
        &json!([release_json("one")]),
    );
    let search = SearchQuery::new("ubuntu")
        .search_type(prowlarr_core::models::SearchType::Search)
        .indexer(IndexerId::new(7).unwrap())
        .indexer(IndexerId::new(8).unwrap())
        .category(CategoryId::new(2000).expect("positive"))
        .limit(100)
        .offset(0);

    let releases = client_for(&server).search().search(search).await.unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::GET);
    assert_eq!(requests[0].path, "/api/v1/search");
    assert_eq!(
        query(&requests[0]),
        [
            ("query", "ubuntu"),
            ("type", "search"),
            ("indexerIds", "7"),
            ("indexerIds", "8"),
            ("categories", "2000"),
            ("limit", "100"),
            ("offset", "0"),
        ]
    );
    assert_eq!(releases, vec![release_body("one")]);
}

#[tokio::test]
async fn default_search_query_sends_no_query_string() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/search", 200, &json!([]));

    let releases = client_for(&server)
        .search()
        .search(SearchQuery::default())
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::GET);
    assert_eq!(requests[0].path, "/api/v1/search");
    assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
    assert_eq!(releases, [] as [Release; 0]);
}

#[tokio::test]
async fn search_handle_grab_sends_borrowed_release_and_returns_release() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/search",
        200,
        &release_json("grabbed"),
    );
    let release = release_body("one");

    let result = client_for(&server).search().grab(&release).await.unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::POST);
    assert_eq!(requests[0].path, "/api/v1/search");
    assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
    assert_eq!(json_body(&requests[0]), Some(release_json("one")));
    assert_eq!(result, release_body("grabbed"));
}

#[tokio::test]
async fn search_handle_grab_bulk_sends_borrowed_releases_and_returns_releases() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/search/bulk",
        200,
        &json!([release_json("one"), release_json("two")]),
    );
    let releases = [release_body("one"), release_body("two")];

    let result = client_for(&server)
        .search()
        .grab_bulk(&releases)
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::POST);
    assert_eq!(requests[0].path, "/api/v1/search/bulk");
    assert_eq!(query(&requests[0]), [] as [(&str, &str); 0]);
    assert_eq!(
        json_body(&requests[0]),
        Some(json!([release_json("one"), release_json("two")]))
    );
    assert_eq!(result, releases);
}
