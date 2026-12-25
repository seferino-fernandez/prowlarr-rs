#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

//! Request and response contracts shared by every generic resource, run once
//! per resource: the CRUD contract for the five providers, application
//! profiles, and tags, and the provider capabilities for the five providers.

use std::fmt::Debug;

use crate::common::{API_KEY, client_for, json_body, logged, query};
use prowlarr_core::client::{BulkProvider, ProviderResource, Resource};
use prowlarr_core::models::{
    AppProfile, Application, ApplicationBulk, DownloadClient, DownloadClientBulk, Indexer,
    IndexerBulk, IndexerProxy, Notification, Tag, UnknownFields,
};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Error, ForceSave, ForceTest, Method, ProviderValidationFailure};
use serde_json::{Value, json};

const SECRET: &str = "sentinel-provider-secret";

/// The route templates of the resource under `/api/v1/{path}`.
#[derive(Clone, Copy)]
struct Routes {
    path: &'static str,
    collection: &'static str,
    item: &'static str,
    schema: &'static str,
    test: &'static str,
    test_all: &'static str,
    action: &'static str,
    bulk: &'static str,
}

macro_rules! routes {
    ($path:literal) => {
        Routes {
            path: $path,
            collection: concat!("/api/v1/", $path),
            item: concat!("/api/v1/", $path, "/{id}"),
            schema: concat!("/api/v1/", $path, "/schema"),
            test: concat!("/api/v1/", $path, "/test"),
            test_all: concat!("/api/v1/", $path, "/testall"),
            action: concat!("/api/v1/", $path, "/action/{name}"),
            bulk: concat!("/api/v1/", $path, "/bulk"),
        }
    };
}

fn resource_json(id: Option<i32>) -> Value {
    match id {
        Some(id) => json!({"id": id, "name": "Sample", "implementation": "Sample"}),
        None => json!({"name": "Sample", "implementation": "Sample"}),
    }
}

fn resource<R: Resource>(id: Option<i32>) -> R {
    serde_json::from_value(resource_json(id)).unwrap()
}

fn typed_id<R: Resource>(id: i32) -> R::Id {
    serde_json::from_value(json!(id)).unwrap()
}

fn to_json<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

/// Returns the error without requiring `Debug` on the generic success type.
fn expect_err<T>(result: prowlarr_core::Result<T>) -> Error {
    result.err().unwrap()
}

/// Asserts that `request` was a `method` to `path` with exactly the query
/// pairs `query_pairs` and the JSON body `body`, or no body when `body` is
/// `None`.
fn assert_request(
    request: &PreparedRequest,
    method: &Method,
    path: &str,
    query_pairs: &[(&str, &str)],
    body: Option<&Value>,
) {
    assert_eq!(&request.method, method, "{request:?}");
    assert_eq!(request.path, path, "{request:?}");
    assert_eq!(query(request), query_pairs, "{request:?}");
    match body {
        Some(body) => assert_eq!(json_body(request).as_ref(), Some(body), "{request:?}"),
        None => assert_eq!(request.body, PreparedBody::None, "{request:?}"),
    }
}

/// Asserts that `server` received exactly one request, matching like
/// [`assert_request`].
fn assert_only_request(
    server: &InMemory,
    method: &Method,
    path: &str,
    query_pairs: &[(&str, &str)],
    body: Option<&Value>,
) {
    let requests: [PreparedRequest; 1] = server.requests().try_into().unwrap();
    assert_request(&requests[0], method, path, query_pairs, body);
}

/// The save options a create or update sends, with the exact query pairs
/// they put on the request.
type Save<R> = (
    <R as Resource>::SaveOptions,
    &'static [(&'static str, &'static str)],
);

/// Asserts that an update of `R` refuses a body whose ID key is in another case.
async fn refuse_id_in_another_case<R: Resource + Debug>(options: R::SaveOptions) {
    let server = InMemory::new();
    for key in ["Id", "ID", "iD"] {
        let body = Value::Object([(key.to_string(), json!(70))].into_iter().collect());
        let body: R = serde_json::from_value(body).unwrap();
        let refused = client_for(&server)
            .resources::<R>()
            .update(typed_id::<R>(7), &body, options)
            .await
            .unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!(
                "invalid input for id: the body has `{key}`, which Prowlarr reads as `id`; use `id`"
            )
        );
    }
    assert_eq!(server.requests(), [] as [PreparedRequest; 0]);
}

#[tokio::test]
async fn an_update_refuses_an_id_key_in_another_case() {
    refuse_id_in_another_case::<Indexer>(ForceSave::No).await;
    refuse_id_in_another_case::<IndexerProxy>(ForceSave::No).await;
    refuse_id_in_another_case::<Application>(ForceSave::No).await;
    refuse_id_in_another_case::<DownloadClient>(ForceSave::No).await;
    refuse_id_in_another_case::<Notification>(ForceSave::No).await;
    refuse_id_in_another_case::<AppProfile>(()).await;
    refuse_id_in_another_case::<Tag>(()).await;
}

/// Runs list, get, create, update, and delete for `R` against
/// `/api/v1/{path}` through the generic resource handle.
///
/// `typed` builds the decoded resource and `wire` its JSON, so each check
/// covers the route, the query, the sent body, and the decoded type. An
/// update sends the body unchanged, with or without its ID, and refuses a body
/// with another resource's ID.
async fn exercise_crud<R: Resource + PartialEq + Debug>(
    routes: Routes,
    typed: fn(Option<i32>) -> R,
    wire: fn(Option<i32>) -> Value,
    create: Save<R>,
    update: Save<R>,
) {
    assert_eq!(R::PATH, routes.path);
    let id = typed_id::<R>(7);
    let server = InMemory::new();
    server.respond_json(Method::GET, routes.collection, 200, &json!([wire(Some(7))]));
    server.respond_json(Method::GET, routes.item, 200, &wire(Some(7)));
    server.respond_json(Method::POST, routes.collection, 201, &wire(Some(7)));
    server.respond_json(Method::PUT, routes.item, 202, &wire(Some(7)));
    server.respond_json(Method::PUT, routes.item, 202, &wire(Some(7)));
    server.respond(Method::DELETE, routes.item, 204, "");
    let client = client_for(&server);
    let resources = client.resources::<R>();

    assert_eq!(resources.list().await.unwrap(), vec![typed(Some(7))]);
    assert_eq!(resources.get(id).await.unwrap(), typed(Some(7)));
    assert_eq!(
        resources.create(&typed(None), create.0).await.unwrap(),
        typed(Some(7))
    );
    for body in [typed(Some(7)), typed(None)] {
        assert_eq!(
            resources.update(id, &body, update.0).await.unwrap(),
            typed(Some(7))
        );
    }
    let refused = resources
        .update(id, &typed(Some(70)), update.0)
        .await
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "invalid input for id: the body has id 70, but the update is for 7"
    );
    resources.delete(id).await.unwrap();

    let item = format!("{}/7", routes.collection);
    let requests: [PreparedRequest; 6] = server.requests().try_into().unwrap();
    assert_request(&requests[0], &Method::GET, routes.collection, &[], None);
    assert_request(&requests[1], &Method::GET, &item, &[], None);
    assert_request(
        &requests[2],
        &Method::POST,
        routes.collection,
        create.1,
        Some(&wire(None)),
    );
    for (request, body_id) in [(&requests[3], Some(7)), (&requests[4], None)] {
        assert_request(request, &Method::PUT, &item, update.1, Some(&wire(body_id)));
    }
    assert_request(&requests[5], &Method::DELETE, &item, &[], None);
}

/// Runs the provider-only schema, test, and action operations for `R`
/// against `/api/v1/{path}`.
async fn exercise<R: ProviderResource>(routes: Routes) {
    assert_eq!(R::PATH, routes.path);
    let candidate = resource::<R>(None);
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        routes.schema,
        200,
        &json!([resource_json(None)]),
    );
    server.respond(Method::POST, routes.test, 200, "");
    server.respond_json(
        Method::POST,
        routes.test,
        400,
        &json!([{
            "propertyName": "BaseUrl",
            "errorMessage": "is unreachable",
            "attemptedValue": SECRET
        }]),
    );
    server.respond_json(
        Method::POST,
        routes.action,
        200,
        &json!({"token": SECRET, "count": 2}),
    );
    let client = client_for(&server);
    let providers = client.providers::<R>();

    let schemas = providers.schemas().await.unwrap();
    assert_eq!(to_json(&schemas), json!([resource_json(None)]));

    let valid = providers.test(&candidate, ForceTest::No).await.unwrap();
    assert!(valid.is_valid);
    assert_eq!(valid.failures, [] as [ProviderValidationFailure; 0]);

    let invalid = providers.test(&candidate, ForceTest::Yes).await.unwrap();
    assert!(!invalid.is_valid);
    assert_eq!(
        to_json(&invalid.failures),
        json!([{
            "propertyName": "BaseUrl",
            "errorMessage": "is unreachable",
            "attemptedValue": SECRET
        }])
    );
    assert!(!format!("{invalid:?}").contains(SECRET));

    let result = providers.action("a/b c", &candidate).await.unwrap();
    assert_eq!(result.as_value().get("count"), Some(&json!(2)));
    assert!(!format!("{result:?}").contains(SECRET));

    let candidate = to_json(&candidate);
    let requests: [PreparedRequest; 4] = server.requests().try_into().unwrap();
    assert_request(&requests[0], &Method::GET, routes.schema, &[], None);
    assert_request(
        &requests[1],
        &Method::POST,
        routes.test,
        &[("forceTest", "false")],
        Some(&candidate),
    );
    assert_request(
        &requests[2],
        &Method::POST,
        routes.test,
        &[("forceTest", "true")],
        Some(&candidate),
    );
    assert_request(
        &requests[3],
        &Method::POST,
        &format!("{}/action/a%2Fb%20c", routes.collection),
        &[],
        Some(&candidate),
    );
}

/// Checks that both 200 and 400 test-all bodies decode into typed results.
async fn exercise_test_all<R: ProviderResource>(routes: Routes) {
    let valid_server = answering(
        Method::POST,
        routes.test_all,
        200,
        json!([{
            "id": 7,
            "isValid": true,
            "validationFailures": []
        }])
        .to_string(),
    );
    let invalid_server = answering(
        Method::POST,
        routes.test_all,
        400,
        json!([{
            "id": 8,
            "isValid": false,
            "validationFailures": [{
                "propertyName": "BaseUrl",
                "errorMessage": "is unreachable"
            }]
        }])
        .to_string(),
    );

    let valid = client_for(&valid_server)
        .providers::<R>()
        .test_all()
        .await
        .unwrap();
    let invalid = client_for(&invalid_server)
        .providers::<R>()
        .test_all()
        .await
        .unwrap();

    assert_eq!(valid.len(), 1);
    let first_valid = valid.first().unwrap();
    assert_eq!(first_valid.id.to_string(), "7");
    assert!(first_valid.is_valid);
    assert_eq!(first_valid.failures, [] as [ProviderValidationFailure; 0]);
    assert_eq!(invalid.len(), 1);
    let first_invalid = invalid.first().unwrap();
    assert_eq!(first_invalid.id.to_string(), "8");
    assert!(!first_invalid.is_valid);
    assert_eq!(first_invalid.failures.len(), 1);
    assert_eq!(
        first_invalid.failures.first().unwrap().property_name,
        "BaseUrl"
    );
    for server in [&valid_server, &invalid_server] {
        assert_only_request(server, &Method::POST, routes.test_all, &[], None);
    }
}

/// Checks that test, action and test-all results are as Prowlarr sent them,
/// even where they repeat a submitted secret.
async fn exercise_results_as_sent<R: ProviderResource>(routes: Routes) {
    const SENTINEL: &str = "SENTINEL";
    let body: R = serde_json::from_value(json!({"name": "Echoed", "apiKey": SENTINEL})).unwrap();
    let server = secret_echoes(routes, SENTINEL);
    let client = client_for(&server);
    let providers = client.providers::<R>();

    let tested = providers.test(&body, ForceTest::Yes).await.unwrap();
    assert!(!tested.is_valid);
    assert_eq!(
        to_json(&tested.failures),
        json!([{
            "propertyName": "ApiKey",
            "errorMessage": "invalid credential SENTINEL",
            "attemptedValue": SENTINEL
        }])
    );
    // A failure's `Debug` output can reach a log, so it hides the values.
    assert!(!format!("{tested:?}").contains(SENTINEL), "{tested:?}");

    let acted = providers.action("checkCredential", &body).await.unwrap();
    assert_eq!(
        acted.as_value(),
        &json!({
            "errorMessage": "invalid credential SENTINEL",
            "attemptedValue": SENTINEL,
            "count": 2
        })
    );
    assert!(!format!("{acted:?}").contains(SENTINEL), "{acted:?}");

    let results = providers.test_all().await.unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(
        results.first().unwrap().failures,
        [
            failure_of("ApiKey", "plain sensitive validation: SENTINEL"),
            failure_of("BaseUrl", "URL must use HTTP or HTTPS"),
        ]
    );

    let body = to_json(&body);
    let requests: [PreparedRequest; 3] = server.requests().try_into().unwrap();
    assert_request(
        &requests[0],
        &Method::POST,
        routes.test,
        &[("forceTest", "true")],
        Some(&body),
    );
    assert_request(
        &requests[1],
        &Method::POST,
        &format!("{}/action/checkCredential", routes.collection),
        &[],
        Some(&body),
    );
    assert_request(&requests[2], &Method::POST, routes.test_all, &[], None);
}

fn failure_of(property_name: &str, error_message: &str) -> ProviderValidationFailure {
    ProviderValidationFailure {
        property_name: property_name.to_string(),
        error_message: error_message.to_string(),
        extra: UnknownFields::default(),
    }
}

/// Answers test, action and test-all requests under `routes` with bodies
/// that echo `sentinel`, the secret a request submits.
fn secret_echoes(routes: Routes, sentinel: &str) -> InMemory {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        routes.test,
        400,
        &json!([{
            "propertyName": "ApiKey",
            "errorMessage": format!("invalid credential {sentinel}"),
            "attemptedValue": sentinel
        }]),
    );
    server.respond_json(
        Method::POST,
        routes.action,
        200,
        &json!({
            "errorMessage": format!("invalid credential {sentinel}"),
            "attemptedValue": sentinel,
            "count": 2
        }),
    );
    server.respond_json(
        Method::POST,
        routes.test_all,
        400,
        &json!([{
            "id": 8,
            "isValid": false,
            "validationFailures": [
                {
                    "propertyName": "ApiKey",
                    "errorMessage": format!("plain sensitive validation: {sentinel}")
                },
                {
                    "propertyName": "BaseUrl",
                    "errorMessage": "URL must use HTTP or HTTPS"
                }
            ]
        }]),
    );
    server
}

/// Checks that unsafe action names fail before any request is sent.
async fn exercise_invalid_action_names<R: ProviderResource>() {
    let server = InMemory::new();
    let client = client_for(&server);
    let candidate = resource::<R>(None);

    for name in ["", ".", ".."] {
        let error = expect_err(client.providers::<R>().action(name, &candidate).await);
        assert!(
            matches!(&error, Error::InvalidInput { field: "path", .. }),
            "{name:?}: {error:?}"
        );
    }

    assert_eq!(server.requests(), [] as [PreparedRequest; 0]);
}

/// Checks status mapping and redaction for rejected provider requests.
async fn exercise_errors<R: ProviderResource>(routes: Routes) {
    exercise_test_errors::<R>(routes).await;
    exercise_create_error::<R>(routes).await;
    exercise_test_all_errors::<R>(routes).await;
}

/// A server answering `method` requests to the route template `route` with
/// `status` and `body`.
fn answering(method: Method, route: &'static str, status: u16, body: String) -> InMemory {
    let server = InMemory::new();
    server.respond(method, route, status, body);
    server
}

/// Asserts that `server` received exactly one `method` request to `path`.
fn assert_one_request_to(server: &InMemory, method: &Method, path: &str) {
    let requests: [PreparedRequest; 1] = server.requests().try_into().unwrap();
    assert_eq!(&requests[0].method, method);
    assert_eq!(requests[0].path, path);
}

/// A malformed test answer is a deserialization error naming the endpoint,
/// and a rejected one keeps its status without the secret it echoed.
async fn exercise_test_errors<R: ProviderResource>(routes: Routes) {
    let candidate = resource::<R>(None);

    let malformed_server = answering(
        Method::POST,
        routes.test,
        400,
        r#"["not a failure"]"#.to_owned(),
    );
    let malformed = expect_err(
        client_for(&malformed_server)
            .providers::<R>()
            .test(&candidate, ForceTest::No)
            .await,
    );
    assert!(
        matches!(malformed, Error::Deserialization { endpoint, .. } if endpoint == routes.test),
        "{malformed:?}"
    );
    assert_one_request_to(&malformed_server, &Method::POST, routes.test);

    let rejected_server = answering(
        Method::POST,
        routes.test,
        500,
        json!({"fields": [{"privacy": "apiKey", "value": SECRET}]}).to_string(),
    );
    let rejected = expect_err(
        client_for(&rejected_server)
            .providers::<R>()
            .test(&candidate, ForceTest::Yes)
            .await,
    );
    assert!(matches!(rejected, Error::Api(ref api) if api.status() == 500));
    assert!(!format!("{rejected} {rejected:?}").contains(SECRET));
    assert_one_request_to(&rejected_server, &Method::POST, routes.test);
}

/// A rejected create keeps its status without the attempted secret.
async fn exercise_create_error<R: ProviderResource>(routes: Routes) {
    let create_server = answering(
        Method::POST,
        routes.collection,
        400,
        json!([{
            "propertyName": "ApiKey",
            "errorMessage": "is invalid",
            "attemptedValue": SECRET
        }])
        .to_string(),
    );
    let create = expect_err(
        client_for(&create_server)
            .providers::<R>()
            .create(&resource::<R>(None), ForceSave::No)
            .await,
    );
    assert!(matches!(create, Error::Api(ref api) if api.status() == 400));
    assert!(!format!("{create:?}").contains(SECRET));
    assert_one_request_to(&create_server, &Method::POST, routes.collection);
}

/// Test-all maps 401 and 429 to their variants and caps and redacts a 500 body.
async fn exercise_test_all_errors<R: ProviderResource>(routes: Routes) {
    let auth_server = answering(Method::POST, routes.test_all, 401, String::new());
    let authentication = expect_err(client_for(&auth_server).providers::<R>().test_all().await);
    assert!(matches!(authentication, Error::Authentication));
    assert_one_request_to(&auth_server, &Method::POST, routes.test_all);

    let rate_limit_server = answering(Method::POST, routes.test_all, 429, String::new());
    let rate_limited = expect_err(
        client_for(&rate_limit_server)
            .providers::<R>()
            .test_all()
            .await,
    );
    assert!(matches!(rate_limited, Error::RateLimited { .. }));
    assert_one_request_to(&rate_limit_server, &Method::POST, routes.test_all);

    let failure_server = answering(
        Method::POST,
        routes.test_all,
        500,
        json!({"apiKey": SECRET, "padding": "x".repeat(9_000)}).to_string(),
    );
    let failure = expect_err(
        client_for(&failure_server)
            .providers::<R>()
            .test_all()
            .await,
    );
    assert!(
        matches!(
            &failure,
            Error::Api(api)
                if api.status() == 500
                    && api.message().len() <= 8 * 1024
                    && !logged(api).contains(SECRET)
        ),
        "{failure:?}"
    );
    assert_one_request_to(&failure_server, &Method::POST, routes.test_all);
}

/// Runs bulk update and bulk delete for `R` against `/api/v1/{PATH}/bulk`.
async fn exercise_bulk<R: BulkProvider>(routes: Routes, bulk: &R::Bulk) {
    assert_eq!(R::PATH, routes.path);
    let server = InMemory::new();
    server.respond_json(
        Method::PUT,
        routes.bulk,
        202,
        &json!([resource_json(Some(4)), resource_json(Some(5))]),
    );
    server.respond(Method::DELETE, routes.bulk, 200, "");
    let client = client_for(&server);
    let providers = client.providers::<R>();

    let updated = providers.bulk_update(bulk).await.unwrap();
    providers.bulk_delete(bulk).await.unwrap();

    assert_eq!(
        to_json(&updated),
        json!([resource_json(Some(4)), resource_json(Some(5))])
    );
    let bulk = to_json(bulk);
    let requests: [PreparedRequest; 2] = server.requests().try_into().unwrap();
    assert_request(&requests[0], &Method::PUT, routes.bulk, &[], Some(&bulk));
    assert_request(&requests[1], &Method::DELETE, routes.bulk, &[], Some(&bulk));
}

macro_rules! provider_suite {
    ($($module:ident: $resource:ty, $path:literal;)*) => {
        $(
            mod $module {
                use super::*;

                #[tokio::test]
                async fn crud_operations_use_resource_routes() {
                    exercise_crud::<$resource>(
                        routes!($path),
                        resource::<$resource>,
                        resource_json,
                        (ForceSave::Yes, &[("forceSave", "true")]),
                        (ForceSave::No, &[("forceSave", "false")]),
                    )
                    .await;
                }

                #[tokio::test]
                async fn shared_operations_use_resource_routes() {
                    exercise::<$resource>(routes!($path)).await;
                }

                #[tokio::test]
                async fn results_are_returned_as_prowlarr_sent_them() {
                    exercise_results_as_sent::<$resource>(routes!($path)).await;
                }

                #[tokio::test]
                async fn test_all_decodes_200_and_400_result_arrays() {
                    exercise_test_all::<$resource>(routes!($path)).await;
                }

                #[tokio::test]
                async fn action_rejects_unsafe_names_before_io() {
                    exercise_invalid_action_names::<$resource>().await;
                }

                #[tokio::test]
                async fn rejected_requests_keep_status_mapping_and_redaction() {
                    exercise_errors::<$resource>(routes!($path)).await;
                }
            }
        )*
    };
}

provider_suite! {
    indexer: Indexer, "indexer";
    indexer_proxy: IndexerProxy, "indexerproxy";
    application: Application, "applications";
    download_client: DownloadClient, "downloadclient";
    notification: Notification, "notification";
}

fn app_profile(id: Option<i32>) -> AppProfile {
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

fn app_profile_json(id: Option<i32>) -> Value {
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

fn tag(id: Option<i32>) -> Tag {
    Tag {
        id: id.map(|id| prowlarr_core::models::TagId::new(id).unwrap()),
        label: Some("linux".to_string()),
        ..Tag::default()
    }
}

fn tag_json(id: Option<i32>) -> Value {
    let mut value = json!({"label": "linux"});
    if let (Some(id), Some(object)) = (id, value.as_object_mut()) {
        object.insert("id".to_string(), json!(id));
    }
    value
}

#[tokio::test]
async fn app_profile_crud_operations_use_resource_routes_without_a_query() {
    exercise_crud::<AppProfile>(
        routes!("appprofile"),
        app_profile,
        app_profile_json,
        ((), &[]),
        ((), &[]),
    )
    .await;
}

#[tokio::test]
async fn tag_crud_operations_use_resource_routes_without_a_query() {
    exercise_crud::<Tag>(routes!("tag"), tag, tag_json, ((), &[]), ((), &[])).await;
}

#[tokio::test]
async fn indexer_bulk_operations_use_bulk_route() {
    exercise_bulk::<Indexer>(
        routes!("indexer"),
        &IndexerBulk {
            ids: vec![
                prowlarr_core::models::IndexerId::new(4).unwrap(),
                prowlarr_core::models::IndexerId::new(5).unwrap(),
            ],
            ..IndexerBulk::default()
        },
    )
    .await;
}

#[tokio::test]
async fn application_bulk_operations_use_bulk_route() {
    exercise_bulk::<Application>(
        routes!("applications"),
        &ApplicationBulk {
            ids: vec![
                prowlarr_core::models::ApplicationId::new(4).unwrap(),
                prowlarr_core::models::ApplicationId::new(5).unwrap(),
            ],
            ..ApplicationBulk::default()
        },
    )
    .await;
}

#[tokio::test]
async fn download_client_bulk_operations_use_bulk_route() {
    exercise_bulk::<DownloadClient>(
        routes!("downloadclient"),
        &DownloadClientBulk {
            ids: vec![
                prowlarr_core::models::DownloadClientId::new(4).unwrap(),
                prowlarr_core::models::DownloadClientId::new(5).unwrap(),
            ],
            ..DownloadClientBulk::default()
        },
    )
    .await;
}

/// Error-body masking cases: name, upstream body, request secrets, and the
/// expected API error message.
const API_ERROR_MASKING_CASES: &[(&str, &str, &[&str], &str)] = &[
    (
        "a",
        r#"{"message":"rejected password=hunter2&tail"}"#,
        &["hunter2&tail"],
        "rejected password=********",
    ),
    (
        "b",
        "rejected password=hunter2&tail",
        &["hunter2&tail"],
        "rejected password=********",
    ),
    (
        "b2",
        "rejected password=OTHER",
        &[],
        "rejected password=********",
    ),
    (
        "c",
        r#"{"message":"rejected password=OTHERVALUE"}"#,
        &["pass"],
        "rejected ********word=********",
    ),
    (
        "d",
        r#"[{"propertyName":"password","errorMessage":"OTHER"}]"#,
        &[],
        "password: ********",
    ),
    ("e", r#"{"hunter2":"safe"}"#, &["hunter2"], "********: safe"),
    (
        "f",
        r#"{"other":{"nested":"password\n=\nOTHER"}}"#,
        &[],
        r#"{"other":{"nested":"password\n=\n********"}}"#,
    ),
    (
        "g",
        r#"{"other":{"nested":["password=OTHER","safe diagnostic"]}}"#,
        &[],
        r#"{"other":{"nested":["password=********","safe diagnostic"]}}"#,
    ),
    (
        "h",
        r#"{"n":1e3,"z":{},"a":{}}"#,
        &[],
        r#"{"a":{},"n":1000.0,"z":{}}"#,
    ),
    (
        "i1",
        r#"{"message":"upstream said Xhunter2Y was refused"}"#,
        &["hunter2", "Xhunter2Y"],
        "upstream said ******** was refused",
    ),
    (
        "i2",
        r#"{"message":"upstream said Xhunter2Y was refused"}"#,
        &["Xhunter2Y", "hunter2"],
        "upstream said ******** was refused",
    ),
    (
        "j",
        r#"{"X-Auth-Token":"OTHER"}"#,
        &[],
        "X-Auth-Token: ********",
    ),
    (
        "k",
        r#"{"message":"https://u:p@h password="}"#,
        &[],
        "https://u:********@h password=********",
    ),
];

const DOWNLOAD_CLIENT: Routes = routes!("downloadclient");

/// A download client carrying `secrets` as password fields.
fn download_client_with_passwords(secrets: &[&str]) -> DownloadClient {
    let fields: Vec<_> = secrets
        .iter()
        .enumerate()
        .map(|(index, secret)| {
            json!({"name": format!("credential{index}"), "value": secret, "privacy": "password"})
        })
        .collect();
    serde_json::from_value(json!({
        "name": "Sample", "implementation": "Sample", "fields": fields
    }))
    .unwrap()
}

/// Sends an unforced download-client test of `candidate` to a server
/// answering 500 with `body`, and returns the resulting error.
async fn test_error_for(candidate: &DownloadClient, body: &str) -> Error {
    let server = answering(Method::POST, DOWNLOAD_CLIENT.test, 500, body.to_owned());
    let error = client_for(&server)
        .download_clients()
        .test(candidate, ForceTest::No)
        .await
        .unwrap_err();
    assert_only_request(
        &server,
        &Method::POST,
        "/api/v1/downloadclient/test",
        &[("forceTest", "false")],
        Some(&to_json(candidate)),
    );
    error
}

#[tokio::test]
async fn api_error_masking_cases() {
    let mut failures = Vec::new();
    for (case, body, secrets, expected) in API_ERROR_MASKING_CASES {
        let error = test_error_for(&download_client_with_passwords(secrets), body).await;
        let Error::Api(api) = error else {
            panic!("case {case}: expected Api, got {error:?}");
        };
        assert_eq!(api.status(), 500, "case {case}");
        let logged = logged(&api);
        if logged != *expected {
            failures.push(format!(
                "case {case}: expected {expected:?}, actual {logged:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[tokio::test]
async fn request_secret_form_ranges_mask_api_error_overlaps_and_preserve_context() {
    let candidate = download_client_with_passwords(&["ab", "%62"]);

    let error = test_error_for(&candidate, "value=a%62").await;

    let Error::Api(api) = error else {
        panic!("expected Api, got {error:?}");
    };
    assert_eq!(api.status(), 500);
    assert_eq!(logged(&api), "value=********");
}

#[tokio::test]
async fn combined_free_text_and_secret_ranges_preserve_api_error_key() {
    let candidate = download_client_with_passwords(&["X", "a********b"]);

    let error = test_error_for(&candidate, "password=aX%62").await;

    let Error::Api(api) = error else {
        panic!("expected Api, got {error:?}");
    };
    assert_eq!(api.status(), 500);
    assert_eq!(logged(&api), "password=********");
}

/// A submitted body carrying two request secrets, in containment order.
fn overlapping_request_secrets() -> DownloadClient {
    serde_json::from_value(json!({
        "name": "Sample",
        "implementation": "Sample",
        "fields": [
            {"name": "password", "privacy": "password", "value": "hunter2"},
            {"name": "apiKey", "privacy": "apiKey", "value": "Xhunter2Y"}
        ]
    }))
    .unwrap()
}

/// Runs the download-client action `check` on `candidate` against a server
/// answering 200 with `response`, and returns the action's result.
async fn check_action(
    candidate: &DownloadClient,
    response: &Value,
) -> prowlarr_core::ProviderActionResult {
    let server = InMemory::new();
    server.respond_json(Method::POST, DOWNLOAD_CLIENT.action, 200, response);
    let result = client_for(&server)
        .download_clients()
        .action("check", candidate)
        .await
        .unwrap();
    assert_only_request(
        &server,
        &Method::POST,
        "/api/v1/downloadclient/action/check",
        &[],
        Some(&to_json(candidate)),
    );
    result
}

#[tokio::test]
async fn an_action_result_keeps_the_keys_and_values_that_echo_a_secret() {
    let response = json!({
        "message": "upstream said Xhunter2Y was refused",
        "outer": {"Xhunter2Y": "safe"}
    });

    let result = check_action(&overlapping_request_secrets(), &response).await;

    assert_eq!(result.as_value(), &response);
    assert!(!format!("{result:?}").contains("hunter2"));
}

#[tokio::test]
async fn create_errors_mask_request_secrets() {
    let server = InMemory::new();
    let candidate = overlapping_request_secrets();
    server.respond_json(
        Method::POST,
        DOWNLOAD_CLIENT.collection,
        400,
        &json!([{
            "propertyName": "BaseUrl",
            "errorMessage": "upstream said Xhunter2Y was refused"
        }]),
    );

    let error = client_for(&server)
        .download_clients()
        .create(&candidate, ForceSave::No)
        .await
        .unwrap_err();

    assert!(matches!(&error, Error::Api(api) if api.status() == 400));
    assert!(!error.to_string().contains("hunter2"));
    assert!(!format!("{error:?}").contains("hunter2"));
    assert_only_request(
        &server,
        &Method::POST,
        "/api/v1/downloadclient",
        &[("forceSave", "false")],
        Some(&to_json(&candidate)),
    );
}

#[tokio::test]
async fn an_updated_resource_is_returned_as_sent_and_its_debug_output_is_masked() {
    let server = InMemory::new();
    let candidate = overlapping_request_secrets();
    let mut response = to_json(&candidate);
    response["id"] = json!(7);
    response["passkey"] = json!("Xhunter2Y");
    response["note"] = json!(format!("echo {API_KEY} and Xhunter2Y"));
    response["nested"] = json!([{"Xhunter2Y": "prefix hunter2 suffix"}]);
    server.respond_json(Method::PUT, DOWNLOAD_CLIENT.item, 200, &response);

    let saved = client_for(&server)
        .download_clients()
        .update(typed_id::<DownloadClient>(7), &candidate, ForceSave::No)
        .await
        .unwrap();

    assert_only_request(
        &server,
        &Method::PUT,
        "/api/v1/downloadclient/7",
        &[("forceSave", "false")],
        Some(&to_json(&candidate)),
    );
    assert_eq!(to_json(&saved), response);
    let debug = format!("{saved:?}");
    for key in ["passkey", "note", "nested"] {
        let masked = format!(r#""{key}": String("********")"#);
        assert!(debug.contains(&masked), "{debug}");
    }
    assert!(!debug.contains(API_KEY), "{debug}");
    assert!(!debug.contains("hunter2"), "{debug}");
}

#[tokio::test]
async fn provider_saves_without_secret_echo_preserve_response() {
    for create in [true, false] {
        let server = InMemory::new();
        let candidate = overlapping_request_secrets();
        let response = json!({
            "id": 7, "name": "Saved", "implementation": "Sample",
            "fields": [{"name": "password", "privacy": "password", "value": "different"}],
            "futureSetting": {"items": ["safe", 2, null], "enabled": true}
        });
        let (method, route, path) = if create {
            (
                Method::POST,
                DOWNLOAD_CLIENT.collection,
                "/api/v1/downloadclient",
            )
        } else {
            (
                Method::PUT,
                DOWNLOAD_CLIENT.item,
                "/api/v1/downloadclient/7",
            )
        };
        server.respond_json(method.clone(), route, 200, &response);
        let client = client_for(&server);
        let providers = client.download_clients();

        let saved = if create {
            providers.create(&candidate, ForceSave::No).await
        } else {
            providers
                .update(typed_id::<DownloadClient>(7), &candidate, ForceSave::No)
                .await
        }
        .unwrap();

        assert_only_request(
            &server,
            &method,
            path,
            &[("forceSave", "false")],
            Some(&to_json(&candidate)),
        );
        assert_eq!(to_json(&saved), response);
    }
}

/// Runs an unforced download-client test of `candidate` against a server
/// answering 400 with `failures`, and returns the test's result.
async fn rejected_test(
    candidate: &DownloadClient,
    failures: &Value,
) -> prowlarr_core::ProviderTestResult {
    let server = InMemory::new();
    server.respond_json(Method::POST, DOWNLOAD_CLIENT.test, 400, failures);
    let result = client_for(&server)
        .download_clients()
        .test(candidate, ForceTest::No)
        .await
        .unwrap();
    assert_only_request(
        &server,
        &Method::POST,
        "/api/v1/downloadclient/test",
        &[("forceTest", "false")],
        Some(&to_json(candidate)),
    );
    result
}

#[tokio::test]
async fn a_failed_test_keeps_the_names_and_messages_that_echo_a_secret() {
    let result = rejected_test(
        &overlapping_request_secrets(),
        &json!([
            {"propertyName": "Xhunter2Y", "errorMessage": "safe"},
            {"propertyName": "BaseUrl", "errorMessage": "upstream said Xhunter2Y was refused"}
        ]),
    )
    .await;

    assert!(!result.is_valid);
    assert_eq!(
        result.failures,
        [
            failure_of("Xhunter2Y", "safe"),
            failure_of("BaseUrl", "upstream said Xhunter2Y was refused"),
        ]
    );
}

#[tokio::test]
async fn request_secret_union_masks_plain_text_api_containment() {
    let sent = "upstream said Xhunter2Y was refused";
    let error = test_error_for(&overlapping_request_secrets(), sent).await;

    let Error::Api(api) = error else {
        panic!("expected Api, got {error:?}");
    };
    assert_eq!(api.message(), sent);
    assert_eq!(logged(&api), "upstream said ******** was refused");
}

#[tokio::test]
async fn compound_sensitive_names_register_request_secrets() {
    let candidate: DownloadClient = serde_json::from_value(json!({
        "name": "Sample", "implementation": "Sample", "client_secret_token": "s3cret"
    }))
    .unwrap();

    let sent = "upstream said s3cret was refused";
    let error = test_error_for(&candidate, sent).await;

    let Error::Api(api) = error else {
        panic!("expected Api, got {error:?}");
    };
    assert_eq!(api.message(), sent);
    assert_eq!(logged(&api), "upstream said ******** was refused");
}
