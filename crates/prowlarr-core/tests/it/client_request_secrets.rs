//! Every endpoint that sends a JSON body scrubs its request's secrets the same
//! way: from error bodies, and from the unknown fields of a decoded success
//! body, while modelled fields keep the response's own values.
//!
//! `System::upload_backup` is the one non-JSON body: a streamed multipart
//! upload whose only request secret is the API key, so it has no row here;
//! its own test checks the API key. The decoders the rows do not reach, the
//! provider `test_all` results and a text endpoint's error body, have their
//! own tests too.

#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::future::Future;
use std::pin::Pin;

use prowlarr_core::client::AllowedCommand;
use prowlarr_core::models::{
    AppProfile, AppProfileId, Application, ApplicationBulk, ApplicationId, BackupUpload,
    DownloadClient, DownloadClientBulk, DownloadClientConfig, DownloadClientId, HostConfig,
    Indexer, IndexerBulk, IndexerId, IndexerProxy, IndexerProxyId, LogFileName, Notification,
    NotificationId, Release, Tag, TagId, UiConfig,
};
use prowlarr_core::testing::InMemory;
use prowlarr_core::{Error, ForceSave, ForceTest, Method, ProwlarrClient, SecretString};
use serde::Serialize;
use serde_json::{Value, json};

use crate::common::json_body;

const API_KEY: &str = "request-secrets-api-key";
/// A sensitive value placed in a sensitive-named field of the submitted body.
const BODY_SECRET: &str = "submitted-body-secret";
/// A sensitive value in a field outside `update_host`'s old five-field list.
const HOST_EXTRA_SECRET: &str = "submitted-host-passkey";

type Outcome = Pin<Box<dyn Future<Output = Result<Decoded, Error>> + Send>>;

/// What a row's endpoint decoded, serialized back to JSON.
struct Decoded {
    /// The whole decoded value, or for a list, its first item.
    value: Value,
    /// The decoded value's unknown fields; `None` when the type keeps none.
    unknown: Option<Value>,
}

/// How a row's success body is checked.
enum Success {
    /// The success type keeps unknown fields. `modelled` holds the modelled
    /// fields of the response; `list` wraps the response item in an array.
    UnknownFields { modelled: Value, list: bool },
    /// The success type is opaque JSON the client does not model at all.
    Opaque,
    /// The success type keeps no unknown fields: only the error body is checked.
    ErrorOnly,
}

struct Row {
    name: &'static str,
    method: Method,
    /// The path the request is sent to.
    path: &'static str,
    /// The route template the response is queued under.
    route: &'static str,
    /// The submitted body, as JSON the endpoint's body type decodes.
    body: Value,
    /// A request secret the submitted body carries.
    secret: &'static str,
    success: Success,
    call: fn(ProwlarrClient, Value) -> Outcome,
}

/// A client sending this file's own API key, so that key can be looked for in
/// errors.
fn client_for(server: &InMemory) -> ProwlarrClient {
    ProwlarrClient::builder()
        .api_key(SecretString::from(API_KEY))
        .transport(server.clone())
        .build()
        .unwrap()
}

fn with_unknown<T: Serialize>(value: &T, unknown: &impl Serialize) -> Decoded {
    Decoded {
        value: serde_json::to_value(value).unwrap(),
        unknown: Some(serde_json::to_value(unknown).unwrap()),
    }
}

fn without_unknown<T: Serialize>(value: &T) -> Decoded {
    Decoded {
        value: serde_json::to_value(value).unwrap(),
        unknown: None,
    }
}

fn first<T>(items: &[T]) -> &T {
    items.first().unwrap()
}

/// A provider body whose secret sits in a provider field marked `password`
/// and in a sensitive-named unknown field.
fn provider_body(secret: &str) -> Value {
    json!({
        "id": 1,
        "name": "row provider",
        "fields": [{"name": "password", "privacy": "password", "value": secret}],
        "futureApiKey": {"password": secret}
    })
}

macro_rules! provider_rows {
    ($rows:ident, $label:literal, $route:literal, $model:ty, $id:ty, $client:ident => $handle:expr) => {
        $rows.push(Row {
            name: concat!($label, " create"),
            method: Method::POST,
            path: concat!("/api/v1/", $route),
            route: concat!("/api/v1/", $route),
            body: provider_body(BODY_SECRET),
            secret: BODY_SECRET,
            success: Success::UnknownFields {
                modelled: json!({"id": 1, "name": format!("echo {BODY_SECRET}")}),
                list: false,
            },
            call: |client, body| {
                Box::pin(async move {
                    let body: $model = serde_json::from_value(body).unwrap();
                    let $client = &client;
                    let handle = $handle;
                    let resource = handle.create(&body, ForceSave::No).await?;
                    Ok(with_unknown(&resource, &resource.extra))
                })
            },
        });
        $rows.push(Row {
            name: concat!($label, " update"),
            method: Method::PUT,
            path: concat!("/api/v1/", $route, "/1"),
            route: concat!("/api/v1/", $route, "/{id}"),
            body: provider_body(BODY_SECRET),
            secret: BODY_SECRET,
            success: Success::UnknownFields {
                modelled: json!({"id": 1, "name": format!("echo {BODY_SECRET}")}),
                list: false,
            },
            call: |client, body| {
                Box::pin(async move {
                    let body: $model = serde_json::from_value(body).unwrap();
                    let $client = &client;
                    let handle = $handle;
                    let id = <$id>::new(1).unwrap();
                    let resource = handle.update(id, &body, ForceSave::No).await?;
                    Ok(with_unknown(&resource, &resource.extra))
                })
            },
        });
        $rows.push(Row {
            name: concat!($label, " test"),
            method: Method::POST,
            path: concat!("/api/v1/", $route, "/test"),
            route: concat!("/api/v1/", $route, "/test"),
            body: provider_body(BODY_SECRET),
            secret: BODY_SECRET,
            // A test result keeps no unknown fields, and a 400 is a typed
            // negative outcome checked by the provider-result tests.
            success: Success::ErrorOnly,
            call: |client, body| {
                Box::pin(async move {
                    let body: $model = serde_json::from_value(body).unwrap();
                    let $client = &client;
                    let handle = $handle;
                    let result = handle.test(&body, ForceTest::No).await?;
                    Ok(without_unknown(&result.is_valid))
                })
            },
        });
        $rows.push(Row {
            name: concat!($label, " action"),
            method: Method::POST,
            path: concat!("/api/v1/", $route, "/action/rowAction"),
            route: concat!("/api/v1/", $route, "/action/{name}"),
            body: provider_body(BODY_SECRET),
            secret: BODY_SECRET,
            success: Success::Opaque,
            call: |client, body| {
                Box::pin(async move {
                    let body: $model = serde_json::from_value(body).unwrap();
                    let $client = &client;
                    let handle = $handle;
                    let result = handle.action("rowAction", &body).await?;
                    Ok(without_unknown(result.as_value()))
                })
            },
        });
    };
}

macro_rules! bulk_rows {
    ($rows:ident, $label:literal, $route:literal, $bulk:ty, $client:ident => $handle:expr) => {
        // A bulk body names resources by ID and carries no sensitive-named
        // field, so its only request secret is the API key.
        $rows.push(Row {
            name: concat!($label, " bulk_update"),
            method: Method::PUT,
            path: concat!("/api/v1/", $route, "/bulk"),
            route: concat!("/api/v1/", $route, "/bulk"),
            body: json!({"ids": [1], "tags": [2]}),
            secret: API_KEY,
            success: Success::UnknownFields {
                modelled: json!({"id": 1, "name": format!("echo {API_KEY}")}),
                list: true,
            },
            call: |client, body| {
                Box::pin(async move {
                    let body: $bulk = serde_json::from_value(body).unwrap();
                    let resources = { let $client = &client; $handle }.bulk_update(&body).await?;
                    let resource = first(&resources);
                    Ok(with_unknown(resource, &resource.extra))
                })
            },
        });
        $rows.push(Row {
            name: concat!($label, " bulk_delete"),
            method: Method::DELETE,
            path: concat!("/api/v1/", $route, "/bulk"),
            route: concat!("/api/v1/", $route, "/bulk"),
            body: json!({"ids": [1]}),
            secret: API_KEY,
            // A bulk delete has no success body.
            success: Success::ErrorOnly,
            call: |client, body| {
                Box::pin(async move {
                    let body: $bulk = serde_json::from_value(body).unwrap();
                    { let $client = &client; $handle }.bulk_delete(&body).await?;
                    Ok(without_unknown(&()))
                })
            },
        });
    };
}

#[expect(
    clippy::too_many_lines,
    reason = "the table lists every body-sending endpoint in one place"
)]
fn rows() -> Vec<Row> {
    let mut rows = Vec::new();
    provider_rows!(
        rows,
        "indexers",
        "indexer",
        Indexer,
        IndexerId,
        client => client.indexers()
    );
    provider_rows!(
        rows,
        "indexer proxies",
        "indexerproxy",
        IndexerProxy,
        IndexerProxyId,
        client => client.indexers().proxies()
    );
    provider_rows!(
        rows,
        "applications",
        "applications",
        Application,
        ApplicationId,
        client => client.applications()
    );
    provider_rows!(
        rows,
        "download clients",
        "downloadclient",
        DownloadClient,
        DownloadClientId,
        client => client.download_clients()
    );
    provider_rows!(
        rows,
        "notifications",
        "notification",
        Notification,
        NotificationId,
        client => client.notifications()
    );
    bulk_rows!(
        rows,
        "indexers",
        "indexer",
        IndexerBulk,
        client => client.indexers()
    );
    bulk_rows!(
        rows,
        "applications",
        "applications",
        ApplicationBulk,
        client => client.applications()
    );
    bulk_rows!(
        rows,
        "download clients",
        "downloadclient",
        DownloadClientBulk,
        client => client.download_clients()
    );

    rows.push(Row {
        name: "app profiles create",
        method: Method::POST,
        path: "/api/v1/appprofile",
        route: "/api/v1/appprofile",
        body: json!({"name": "row profile", "futureToken": {"password": BODY_SECRET}}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 1, "name": format!("echo {BODY_SECRET}")}),
            list: false,
        },
        call: |client, body| {
            Box::pin(async move {
                let body: AppProfile = serde_json::from_value(body).unwrap();
                let profile = client.applications().profiles().create(&body, ()).await?;
                Ok(with_unknown(&profile, &profile.extra))
            })
        },
    });
    rows.push(Row {
        name: "app profiles update",
        method: Method::PUT,
        path: "/api/v1/appprofile/1",
        route: "/api/v1/appprofile/{id}",
        body: json!({"id": 1, "name": "row profile", "password": BODY_SECRET}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 1, "name": format!("echo {BODY_SECRET}")}),
            list: false,
        },
        call: |client, body| {
            Box::pin(async move {
                let body: AppProfile = serde_json::from_value(body).unwrap();
                let id = AppProfileId::new(1).unwrap();
                let profile = client
                    .applications()
                    .profiles()
                    .update(id, &body, ())
                    .await?;
                Ok(with_unknown(&profile, &profile.extra))
            })
        },
    });
    rows.push(Row {
        name: "tags create",
        method: Method::POST,
        path: "/api/v1/tag",
        route: "/api/v1/tag",
        body: json!({"label": "row-tag", "apiKey": BODY_SECRET}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 3, "label": format!("echo {BODY_SECRET}")}),
            list: false,
        },
        call: |client, body| {
            Box::pin(async move {
                let body: Tag = serde_json::from_value(body).unwrap();
                let tag = client.tags().create(&body, ()).await?;
                Ok(with_unknown(&tag, &tag.extra))
            })
        },
    });
    rows.push(Row {
        name: "tags update",
        method: Method::PUT,
        path: "/api/v1/tag/3",
        route: "/api/v1/tag/{id}",
        body: json!({"id": 3, "label": "row-tag", "apiKey": BODY_SECRET}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 3, "label": format!("echo {BODY_SECRET}")}),
            list: false,
        },
        call: |client, body| {
            Box::pin(async move {
                let body: Tag = serde_json::from_value(body).unwrap();
                let tag = client
                    .tags()
                    .update(TagId::new(3).unwrap(), &body, ())
                    .await?;
                Ok(with_unknown(&tag, &tag.extra))
            })
        },
    });
    rows.push(Row {
        name: "commands run",
        method: Method::POST,
        path: "/api/v1/command",
        route: "/api/v1/command",
        body: Value::Null,
        // A command body is built from an allow-listed command with no
        // sensitive-named field, so its only request secret is the API key.
        secret: API_KEY,
        // A command record keeps no unknown fields.
        success: Success::ErrorOnly,
        call: |client, _| {
            Box::pin(async move {
                let command = client.commands().run(AllowedCommand::CheckHealth).await?;
                Ok(without_unknown(&command.id))
            })
        },
    });
    // A release has no sensitive-named field, so a grab's only request secret
    // is the API key; a release keeps no unknown fields.
    rows.push(Row {
        name: "search grab",
        method: Method::POST,
        path: "/api/v1/search",
        route: "/api/v1/search",
        body: json!({"guid": "row-guid", "indexerId": 1, "title": "Row Release"}),
        secret: API_KEY,
        success: Success::ErrorOnly,
        call: |client, body| {
            Box::pin(async move {
                let release: Release = serde_json::from_value(body).unwrap();
                let grabbed = client.search().grab(&release).await?;
                Ok(without_unknown(&grabbed))
            })
        },
    });
    rows.push(Row {
        name: "search grab_bulk",
        method: Method::POST,
        path: "/api/v1/search/bulk",
        route: "/api/v1/search/bulk",
        body: json!([{"guid": "row-guid", "indexerId": 1, "title": "Row Release"}]),
        secret: API_KEY,
        success: Success::ErrorOnly,
        call: |client, body| {
            Box::pin(async move {
                let releases: Vec<Release> = serde_json::from_value(body).unwrap();
                let grabbed = client.search().grab_bulk(&releases).await?;
                Ok(without_unknown(&grabbed))
            })
        },
    });
    rows.push(Row {
        name: "settings update_host, a typed sensitive field",
        method: Method::PUT,
        path: "/api/v1/config/host/1",
        route: "/api/v1/config/host/{id}",
        body: json!({"id": 1, "instanceName": "Row Host", "proxyPassword": BODY_SECRET}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 1, "instanceName": format!("echo {BODY_SECRET}")}),
            list: false,
        },
        call: update_host,
    });
    rows.push(Row {
        // `passkey` is an unmodelled field whose key name marks it as sensitive.
        name: "settings update_host, a sensitive unknown field",
        method: Method::PUT,
        path: "/api/v1/config/host/1",
        route: "/api/v1/config/host/{id}",
        body: json!({"id": 1, "instanceName": "Row Host", "passkey": HOST_EXTRA_SECRET}),
        secret: HOST_EXTRA_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 1, "instanceName": format!("echo {HOST_EXTRA_SECRET}")}),
            list: false,
        },
        call: update_host,
    });
    rows.push(Row {
        name: "settings update_ui",
        method: Method::PUT,
        path: "/api/v1/config/ui/1",
        route: "/api/v1/config/ui/{id}",
        body: json!({"id": 1, "theme": "auto", "future_secret": BODY_SECRET}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 1, "theme": format!("echo {BODY_SECRET}")}),
            list: false,
        },
        call: |client, body| {
            Box::pin(async move {
                let body: UiConfig = serde_json::from_value(body).unwrap();
                let config = client.settings().ui().update(&body).await?;
                Ok(with_unknown(&config, &config.extra))
            })
        },
    });
    rows.push(Row {
        name: "settings update_download_clients",
        method: Method::PUT,
        path: "/api/v1/config/downloadclient/1",
        route: "/api/v1/config/downloadclient/{id}",
        body: json!({"id": 1, "x_token": BODY_SECRET}),
        secret: BODY_SECRET,
        success: Success::UnknownFields {
            modelled: json!({"id": 1}),
            list: false,
        },
        call: |client, body| {
            Box::pin(async move {
                let body: DownloadClientConfig = serde_json::from_value(body).unwrap();
                let config = client.settings().download_clients().update(&body).await?;
                Ok(with_unknown(&config, &config.extra))
            })
        },
    });
    rows
}

fn update_host(client: ProwlarrClient, body: Value) -> Outcome {
    Box::pin(async move {
        let body: HostConfig = serde_json::from_value(body).unwrap();
        let host = client.settings().host().update(&body).await?;
        Ok(with_unknown(&host, &host.extra))
    })
}

fn mount(server: &InMemory, row: &Row, status: u16, body: &Value) {
    server.respond_json(row.method.clone(), row.route, status, body);
}

/// Checks that the row's one request went to its route and sent a JSON body
/// carrying the row's secret, so the secret the response is scrubbed of came
/// from the body that was sent.
fn assert_sent_secret(server: &InMemory, row: &Row) {
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "{}: request count", row.name);
    let request = first(&requests);
    assert_eq!(request.method, row.method, "{}: method", row.name);
    assert_eq!(request.route, row.route, "{}: route", row.name);
    assert_eq!(request.path, row.path, "{}: path", row.name);
    let sent = json_body(request).unwrap();
    if row.secret == BODY_SECRET || row.secret == HOST_EXTRA_SECRET {
        assert!(
            sent.to_string().contains(row.secret),
            "{}: the submitted body did not carry its secret",
            row.name
        );
    }
}

fn echo(secret: &str) -> Value {
    json!({
        secret: [secret, {"nested": format!("prefix {secret} suffix")}],
        "deep": {"deeper": {secret: format!("echo {secret}")}}
    })
}

#[tokio::test]
async fn request_secrets_echoed_in_error_bodies_never_survive() {
    for row in rows() {
        for status in [409, 500] {
            let server = InMemory::new();
            let mut body = echo(row.secret);
            body["message"] = json!(format!("rejected {}", row.secret));
            mount(&server, &row, status, &body);

            let Err(error) = (row.call)(client_for(&server), row.body.clone()).await else {
                panic!("{} returned success for HTTP {status}", row.name);
            };

            assert_sent_secret(&server, &row);
            let display = error.to_string();
            let debug = format!("{error:?}");
            assert!(
                !display.contains(row.secret),
                "{} HTTP {status}: Display leaked the request secret: {display}",
                row.name
            );
            assert!(
                !debug.contains(row.secret),
                "{} HTTP {status}: Debug leaked the request secret: {debug}",
                row.name
            );
        }
    }
}

#[tokio::test]
async fn request_secrets_echoed_in_unknown_fields_never_survive() {
    for row in rows() {
        let response = match &row.success {
            Success::ErrorOnly => continue,
            Success::Opaque => echo(row.secret),
            Success::UnknownFields { modelled, list } => {
                let mut item = echo(row.secret);
                for (key, value) in modelled.as_object().unwrap() {
                    item[key] = value.clone();
                }
                if *list { json!([item]) } else { item }
            }
        };
        let server = InMemory::new();
        mount(&server, &row, 200, &response);

        let decoded = (row.call)(client_for(&server), row.body.clone())
            .await
            .unwrap_or_else(|error| panic!("{}: {error}", row.name));

        assert_sent_secret(&server, &row);
        match &row.success {
            Success::ErrorOnly => {}
            Success::Opaque => {
                let value = decoded.value.to_string();
                assert!(
                    !value.contains(row.secret),
                    "{}: opaque result kept the request secret: {value}",
                    row.name
                );
                assert_eq!(
                    decoded.value["deep"]["deeper"].as_object().unwrap().len(),
                    1
                );
            }
            Success::UnknownFields { modelled, .. } => {
                let unknown = decoded.unknown.unwrap();
                let text = unknown.to_string();
                assert!(
                    !text.contains(row.secret),
                    "{}: unknown fields kept the request secret: {text}",
                    row.name
                );
                assert!(
                    unknown.get("deep").is_some(),
                    "{}: unknown fields were dropped: {text}",
                    row.name
                );
                for (key, value) in modelled.as_object().unwrap() {
                    assert_eq!(
                        &decoded.value[key], value,
                        "{}: modelled field {key} differs from the response",
                        row.name
                    );
                }
            }
        }
    }
}

/// Checks that `server` received exactly one request, sent to `path`.
fn assert_one_request(server: &InMemory, verb: &Method, path: &str) {
    let requests = server.requests();
    assert_eq!(requests.len(), 1, "{verb} {path}: request count");
    assert_eq!(&first(&requests).method, verb);
    assert_eq!(first(&requests).path, path);
}

fn assert_error_masks_api_key(endpoint: &str, error: &Error) {
    let display = error.to_string();
    let debug = format!("{error:?}");
    assert!(
        display.contains("rejected"),
        "{endpoint}: the error lost the upstream message: {display}"
    );
    assert!(
        !display.contains(API_KEY),
        "{endpoint}: Display leaked the API key: {display}"
    );
    assert!(
        !debug.contains(API_KEY),
        "{endpoint}: Debug leaked the API key: {debug}"
    );
}

#[tokio::test]
async fn api_key_echoed_in_test_all_failures_never_survives() {
    let mut leaks = Vec::new();
    for status in [200, 400] {
        let server = InMemory::new();
        server.respond_json(
            Method::POST,
            "/api/v1/indexer/testall",
            status,
            &json!([{
                "id": 7,
                "isValid": false,
                "validationFailures": [
                    {
                        "propertyName": "BaseUrl",
                        "errorMessage": format!("rejected apikey={API_KEY}")
                    },
                    {
                        "propertyName": format!("Field {API_KEY}"),
                        "errorMessage": "is required"
                    }
                ]
            }]),
        );

        let results = client_for(&server).indexers().test_all().await.unwrap();

        assert_one_request(&server, &Method::POST, "/api/v1/indexer/testall");
        let failures = &first(&results).failures;
        assert_eq!(failures.len(), 2, "HTTP {status}");
        for failure in failures {
            if failure.error_message.contains(API_KEY) {
                leaks.push(format!(
                    "HTTP {status} errorMessage: {}",
                    failure.error_message
                ));
            }
            if failure.property_name.contains(API_KEY) {
                leaks.push(format!(
                    "HTTP {status} propertyName: {}",
                    failure.property_name
                ));
            }
        }
        assert!(
            first(failures)
                .error_message
                .starts_with("rejected apikey="),
            "HTTP {status}: the unmasked part of errorMessage changed: {}",
            first(failures).error_message
        );
    }
    assert!(leaks.is_empty(), "test_all kept the API key: {leaks:#?}");
}

#[tokio::test]
async fn api_key_echoed_in_multipart_upload_error_never_survives() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/system/backup/restore/upload",
        500,
        &json!({"message": format!("rejected upload for {API_KEY}")}),
    );
    let upload = BackupUpload::from_bytes("backup.zip", b"backup-bytes".to_vec()).unwrap();

    let error = client_for(&server)
        .system()
        .upload_backup(upload)
        .await
        .unwrap_err();

    assert_one_request(
        &server,
        &Method::POST,
        "/api/v1/system/backup/restore/upload",
    );
    assert_error_masks_api_key("upload_backup", &error);
}

#[tokio::test]
async fn api_key_echoed_in_text_endpoint_error_never_survives() {
    let server = InMemory::new();
    server.respond(
        Method::GET,
        "/api/v1/log/file/{filename}",
        500,
        format!("rejected log read for {API_KEY}"),
    );
    let filename = LogFileName::new("prowlarr.txt").unwrap();

    let error = client_for(&server)
        .logs()
        .file(&filename)
        .await
        .unwrap_err();

    assert_one_request(&server, &Method::GET, "/api/v1/log/file/prowlarr.txt");
    assert_error_masks_api_key("logs file", &error);
}
