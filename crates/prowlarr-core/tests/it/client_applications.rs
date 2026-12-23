//! Exercises the application-profile single-template read.
//!
//! The application-profile CRUD routes run through the generic resource
//! exercise in `providers.rs`.

use crate::common::{client_for, query};
use prowlarr_core::Method;
use prowlarr_core::models::AppProfile;
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use serde_json::{Value, json};

#[expect(clippy::unwrap_used, reason = "fixture identifiers are positive")]
fn profile_body(id: Option<i32>) -> AppProfile {
    AppProfile {
        id: id.map(|id| prowlarr_core::models::AppProfileId::new(id).unwrap()),
        name: Some("Standard".to_string()),
        enable_rss: Some(true),
        enable_automatic_search: Some(true),
        enable_interactive_search: Some(false),
        minimum_seeders: Some(10),
        ..AppProfile::default()
    }
}

fn profile_json(id: Option<i32>) -> Value {
    let mut value = json!({
        "name": "Standard",
        "enableRss": true,
        "enableAutomaticSearch": true,
        "enableInteractiveSearch": false,
        "minimumSeeders": 10
    });
    if let (Some(id), Some(object)) = (id, value.as_object_mut()) {
        object.insert("id".to_string(), json!(id));
    }
    value
}

#[tokio::test]
async fn profiles_schemas_reads_exactly_one_template() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/appprofile/schema",
        200,
        &profile_json(None),
    );

    let result = client_for(&server)
        .applications()
        .profiles()
        .schemas()
        .await
        .unwrap();

    assert_eq!(result, profile_body(None));
    let [request]: [PreparedRequest; 1] = server.requests().try_into().unwrap();
    assert_eq!(request.method, Method::GET);
    assert_eq!(request.path, "/api/v1/appprofile/schema");
    assert_eq!(query(&request), [] as [(&str, &str); 0]);
    assert_eq!(request.body, PreparedBody::None);
}
