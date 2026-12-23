//! URL and query invariants at the curated client boundary.

use crate::common::{client_for, json_body, query};
use prowlarr_core::models::{DownloadClientConfig, HostConfig, Indexer, SearchType, UiConfig};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Config, Error, Method, ProwlarrClient, SearchQuery};
use serde_json::json;

#[tokio::test]
async fn path_segments_are_encoded() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/indexer/action/{name}",
        200,
        &json!({}),
    );
    let client = client_for(&server);

    for name in ["a/b", "a b"] {
        client
            .indexers()
            .action(name, &Indexer::default())
            .await
            .unwrap();
    }

    let requests = server.requests();
    assert_eq!(
        requests
            .iter()
            .map(|request| (&request.method, request.path.as_str()))
            .collect::<Vec<_>>(),
        [
            (&Method::POST, "/api/v1/indexer/action/a%2Fb"),
            (&Method::POST, "/api/v1/indexer/action/a%20b"),
        ]
    );
    for request in &requests {
        assert_eq!(request.query, Vec::<(String, String)>::new());
        assert_eq!(
            json_body(request),
            Some(serde_json::to_value(Indexer::default()).unwrap())
        );
    }
}

#[tokio::test]
async fn search_query_types_encode_their_rules() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/search", 200, &json!([]));

    client_for(&server)
        .search()
        .search(
            SearchQuery::new("x")
                .search_type(SearchType::TvSearch)
                .limit(25),
        )
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, Method::GET);
    assert_eq!(requests[0].path, "/api/v1/search");
    assert_eq!(
        query(&requests[0]),
        [("query", "x"), ("type", "tvsearch"), ("limit", "25")]
    );
    assert_eq!(requests[0].body, PreparedBody::None);
}

#[tokio::test]
async fn settings_updates_require_a_body_id_before_any_request() {
    let server = InMemory::new();
    let client = client_for(&server);
    let errors = [
        client
            .settings()
            .host()
            .update(&HostConfig::default())
            .await
            .unwrap_err(),
        client
            .settings()
            .ui()
            .update(&UiConfig::default())
            .await
            .unwrap_err(),
        client
            .settings()
            .download_clients()
            .update(&DownloadClientConfig::default())
            .await
            .unwrap_err(),
    ];
    for error in errors {
        assert!(matches!(error, Error::InvalidInput { field: "id", .. }));
    }
    assert_eq!(server.requests(), Vec::<PreparedRequest>::new());
}

#[test]
fn missing_api_key_is_rejected() {
    assert!(matches!(
        ProwlarrClient::from_config(&Config::default()),
        Err(Error::MissingApiKey)
    ));
}
