//! Exercises the tag-only reads.
//!
//! The tag CRUD routes run through the generic resource exercise in
//! `providers.rs`.

use crate::common::client_for;
use prowlarr_core::Method;
use prowlarr_core::models::{ApplicationId, IndexerId, IndexerProxyId, NotificationId, TagId};
use prowlarr_core::testing::{InMemory, PreparedBody};
use serde_json::json;

#[test]
fn constructing_tags_handle_performs_no_io() {
    let server = InMemory::new();
    let client = client_for(&server);

    let _tags = client.tags();

    assert_eq!(server.requests(), []);
}

#[tokio::test]
async fn tags_handle_delegates_detail_list_and_get() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/tag/detail",
        200,
        &json!([{
            "id": 1,
            "label": "movies",
            "notificationIds": [],
            "indexerIds": [4, 9],
            "indexerProxyIds": [],
            "applicationIds": [2]
        }]),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/tag/detail/{id}",
        200,
        &json!({
            "id": 1,
            "label": "movies",
            "notificationIds": [3],
            "indexerIds": [4, 9],
            "indexerProxyIds": [5],
            "applicationIds": [2]
        }),
    );
    let client = client_for(&server);

    let details = client.tags().list_details().await.unwrap();
    let detail = client
        .tags()
        .get_details(TagId::new(1).unwrap())
        .await
        .unwrap();

    let requests = server.requests();
    assert_eq!(
        requests
            .iter()
            .map(|request| (&request.method, request.path.as_str()))
            .collect::<Vec<_>>(),
        [
            (&Method::GET, "/api/v1/tag/detail"),
            (&Method::GET, "/api/v1/tag/detail/1"),
        ]
    );
    for request in &requests {
        assert_eq!(request.query, []);
        assert_eq!(request.body, PreparedBody::None);
    }
    assert_eq!(
        details[0].indexer_ids,
        Some(vec![IndexerId::new(4).unwrap(), IndexerId::new(9).unwrap()])
    );
    assert_eq!(
        details[0].application_ids,
        Some(vec![ApplicationId::new(2).unwrap()])
    );
    assert_eq!(detail.id, Some(TagId::new(1).unwrap()));
    assert_eq!(
        detail.notification_ids,
        Some(vec![NotificationId::new(3).unwrap()])
    );
    assert_eq!(
        detail.indexer_proxy_ids,
        Some(vec![IndexerProxyId::new(5).unwrap()])
    );
}
