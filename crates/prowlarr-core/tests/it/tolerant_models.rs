#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

//! Verifies that responses from a newer Prowlarr decode and save back intact.

use crate::common::{client_for, json_body, query};
use prowlarr_core::models::{
    AppProfileId, ApplicationId, DownloadClientId, DownloadProtocol, HealthCheckResult, IndexerId,
    IndexerProxyId, NotificationId, TagId,
};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{ForceSave, Method};
use serde_json::{Value, json};

/// Serves `body` on `get_route` and on `save_route`, both route templates.
fn respond_get_then_save(
    server: &InMemory,
    get_route: &'static str,
    save_method: Method,
    save_route: &'static str,
    body: &Value,
) {
    server.respond_json(Method::GET, get_route, 200, body);
    server.respond_json(save_method, save_route, 200, body);
}

/// Asserts that exactly one plain GET of `get_path` was followed by one save
/// to `save_path` carrying exactly `body`.
fn assert_get_then_save(
    server: &InMemory,
    get_path: &str,
    save_method: &Method,
    save_path: &str,
    body: &Value,
) {
    let [get, save]: [PreparedRequest; 2] = server.requests().try_into().unwrap();
    assert_plain_get(&get, get_path);
    assert_eq!(&save.method, save_method);
    assert_eq!(save.path, save_path);
    assert_eq!(json_body(&save).as_ref(), Some(body));
}

/// Asserts that `server` received exactly one plain GET of `path`.
fn assert_one_plain_get(server: &InMemory, path: &str) {
    let [get]: [PreparedRequest; 1] = server.requests().try_into().unwrap();
    assert_plain_get(&get, path);
}

/// Asserts that `request` was a GET of `path` with no query and no body.
fn assert_plain_get(request: &PreparedRequest, path: &str) {
    assert_eq!(request.method, Method::GET);
    assert_eq!(request.path, path);
    assert_eq!(query(request), [] as [(&str, &str); 0]);
    assert_eq!(request.body, PreparedBody::None);
}

fn provider_field(name: &str, value: &str) -> Value {
    json!({"name": name, "value": value, "privacy": "normal"})
}

#[tokio::test]
async fn download_client_list_decodes_an_unrecognized_protocol() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/downloadclient",
        200,
        &json!([
            {"id": 1, "name": "qBittorrent", "implementation": "QBittorrent", "protocol": "torrent"},
            {"id": 2, "name": "Archive", "implementation": "FtpClient", "protocol": "ftp"}
        ]),
    );

    let clients = client_for(&server).download_clients().list().await.unwrap();

    assert_eq!(clients.len(), 2);
    assert_eq!(clients[0].protocol, Some(DownloadProtocol::Torrent));
    assert_eq!(
        clients[1].protocol,
        Some(DownloadProtocol::Other("ftp".to_string()))
    );
    assert_one_plain_get(&server, "/api/v1/downloadclient");
}

#[tokio::test]
async fn health_list_decodes_an_unrecognized_check_type() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/health",
        200,
        &json!([
            {"source": "IndexerStatusCheck", "type": "warning", "message": "Indexers unavailable"},
            {"source": "FutureCheck", "type": "critical", "message": "Needs attention"}
        ]),
    );

    let checks = client_for(&server).system().health().await.unwrap();

    assert_eq!(checks[0].r#type, Some(HealthCheckResult::Warning));
    assert_eq!(
        checks[1].r#type,
        Some(HealthCheckResult::Other("critical".to_string()))
    );
    assert_one_plain_get(&server, "/api/v1/health");
}

#[tokio::test]
async fn indexer_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 4,
        "name": "Example Indexer",
        "fields": [provider_field("baseUrl", "https://indexer.example.invalid")],
        "implementation": "Torznab",
        "configContract": "TorznabSettings",
        "enable": true,
        "protocol": "torrent",
        "priority": 25,
        "tags": [1],
        "futureIndexerSetting": {"mode": "strict", "retries": 3}
    });
    respond_get_then_save(
        &server,
        "/api/v1/indexer/{id}",
        Method::PUT,
        "/api/v1/indexer/{id}",
        &body,
    );
    let client = client_for(&server);
    let id = IndexerId::new(4).unwrap();

    let indexer = client.indexers().get(id).await.unwrap();
    assert_eq!(
        indexer.extra.get("futureIndexerSetting"),
        Some(&json!({"mode": "strict", "retries": 3}))
    );
    let saved = client
        .indexers()
        .update(id, &indexer, ForceSave::No)
        .await
        .unwrap();

    assert_eq!(saved, indexer);
    assert_get_then_save(
        &server,
        "/api/v1/indexer/4",
        &Method::PUT,
        "/api/v1/indexer/4",
        &body,
    );
}

#[tokio::test]
async fn application_create_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 2,
        "name": "Sonarr",
        "fields": [provider_field("baseUrl", "http://sonarr.example.invalid:8989")],
        "implementation": "Sonarr",
        "configContract": "SonarrSettings",
        "syncLevel": "fullSync",
        "enable": true,
        "tags": [],
        "futureApplicationSetting": ["movies", "tv"]
    });
    respond_get_then_save(
        &server,
        "/api/v1/applications/{id}",
        Method::POST,
        "/api/v1/applications",
        &body,
    );
    let client = client_for(&server);

    let application = client
        .applications()
        .get(ApplicationId::new(2).unwrap())
        .await
        .unwrap();
    assert_eq!(
        application.extra.get("futureApplicationSetting"),
        Some(&json!(["movies", "tv"]))
    );
    let saved = client
        .applications()
        .create(&application, ForceSave::No)
        .await
        .unwrap();

    assert_eq!(saved, application);
    assert_get_then_save(
        &server,
        "/api/v1/applications/2",
        &Method::POST,
        "/api/v1/applications",
        &body,
    );
}

#[tokio::test]
async fn indexer_proxy_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 5,
        "name": "FlareSolverr",
        "fields": [provider_field("host", "http://flaresolverr.example.invalid:8191/")],
        "implementation": "FlareSolverr",
        "configContract": "FlareSolverrSettings",
        "tags": [1],
        "futureProxySetting": "value"
    });
    respond_get_then_save(
        &server,
        "/api/v1/indexerproxy/{id}",
        Method::PUT,
        "/api/v1/indexerproxy/{id}",
        &body,
    );
    let client = client_for(&server);
    let id = IndexerProxyId::new(5).unwrap();

    let proxy = client.indexers().proxies().get(id).await.unwrap();
    assert_eq!(proxy.extra.get("futureProxySetting"), Some(&json!("value")));
    let saved = client
        .indexers()
        .proxies()
        .update(id, &proxy, ForceSave::No)
        .await
        .unwrap();

    assert_eq!(saved, proxy);
    assert_get_then_save(
        &server,
        "/api/v1/indexerproxy/5",
        &Method::PUT,
        "/api/v1/indexerproxy/5",
        &body,
    );
}

#[tokio::test]
async fn download_client_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 6,
        "name": "qBittorrent",
        "fields": [provider_field("host", "qbittorrent.example.invalid")],
        "implementation": "QBittorrent",
        "configContract": "QBittorrentSettings",
        "enable": true,
        "protocol": "torrent",
        "priority": 1,
        "tags": [],
        "futureClientSetting": false
    });
    respond_get_then_save(
        &server,
        "/api/v1/downloadclient/{id}",
        Method::PUT,
        "/api/v1/downloadclient/{id}",
        &body,
    );
    let client = client_for(&server);
    let id = DownloadClientId::new(6).unwrap();

    let download_client = client.download_clients().get(id).await.unwrap();
    assert_eq!(
        download_client.extra.get("futureClientSetting"),
        Some(&json!(false))
    );
    let saved = client
        .download_clients()
        .update(id, &download_client, ForceSave::No)
        .await
        .unwrap();

    assert_eq!(saved, download_client);
    assert_get_then_save(
        &server,
        "/api/v1/downloadclient/6",
        &Method::PUT,
        "/api/v1/downloadclient/6",
        &body,
    );
}

#[tokio::test]
async fn notification_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 8,
        "name": "Discord",
        "fields": [provider_field("webHookUrl", "https://discord.example.invalid/hook")],
        "implementation": "Discord",
        "configContract": "DiscordSettings",
        "onGrab": true,
        "onHealthIssue": false,
        "tags": [],
        "futureNotificationSetting": 7
    });
    respond_get_then_save(
        &server,
        "/api/v1/notification/{id}",
        Method::PUT,
        "/api/v1/notification/{id}",
        &body,
    );
    let client = client_for(&server);
    let id = NotificationId::new(8).unwrap();

    let notification = client.notifications().get(id).await.unwrap();
    assert_eq!(
        notification.extra.get("futureNotificationSetting"),
        Some(&json!(7))
    );
    let saved = client
        .notifications()
        .update(id, &notification, ForceSave::No)
        .await
        .unwrap();

    assert_eq!(saved, notification);
    assert_get_then_save(
        &server,
        "/api/v1/notification/8",
        &Method::PUT,
        "/api/v1/notification/8",
        &body,
    );
}

#[tokio::test]
async fn app_profile_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 1,
        "name": "Standard",
        "enableRss": true,
        "enableAutomaticSearch": true,
        "enableInteractiveSearch": true,
        "minimumSeeders": 1,
        "futureProfileSetting": "value"
    });
    respond_get_then_save(
        &server,
        "/api/v1/appprofile/{id}",
        Method::PUT,
        "/api/v1/appprofile/{id}",
        &body,
    );
    let client = client_for(&server);
    let id = AppProfileId::new(1).unwrap();

    let profile = client.applications().profiles().get(id).await.unwrap();
    assert_eq!(
        profile.extra.get("futureProfileSetting"),
        Some(&json!("value"))
    );
    let saved = client
        .applications()
        .profiles()
        .update(id, &profile, ())
        .await
        .unwrap();

    assert_eq!(saved, profile);
    assert_get_then_save(
        &server,
        "/api/v1/appprofile/1",
        &Method::PUT,
        "/api/v1/appprofile/1",
        &body,
    );
}

#[tokio::test]
async fn tag_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({"id": 3, "label": "movies", "futureTagSetting": "blue"});
    respond_get_then_save(
        &server,
        "/api/v1/tag/{id}",
        Method::PUT,
        "/api/v1/tag/{id}",
        &body,
    );
    let client = client_for(&server);
    let id = TagId::new(3).unwrap();

    let tag = client.tags().get(id).await.unwrap();
    assert_eq!(tag.extra.get("futureTagSetting"), Some(&json!("blue")));
    let saved = client.tags().update(id, &tag, ()).await.unwrap();

    assert_eq!(saved, tag);
    assert_get_then_save(
        &server,
        "/api/v1/tag/3",
        &Method::PUT,
        "/api/v1/tag/3",
        &body,
    );
}

#[tokio::test]
async fn host_config_update_sends_back_unknown_fields_and_typed_allowed_hosts() {
    let server = InMemory::new();
    let body = json!({
        "id": 1,
        "bindAddress": "*",
        "port": 9696,
        "instanceName": "Prowlarr",
        "allowedHosts": "prowlarr.example.invalid",
        "trustedNetworks": "",
        "futureHostSetting": "value"
    });
    respond_get_then_save(
        &server,
        "/api/v1/config/host",
        Method::PUT,
        "/api/v1/config/host/{id}",
        &body,
    );
    let client = client_for(&server);

    let host = client.settings().host().get().await.unwrap();
    assert_eq!(
        host.allowed_hosts,
        Some("prowlarr.example.invalid".to_string())
    );
    assert_eq!(host.extra.get("allowedHosts"), None);
    assert_eq!(host.extra.get("futureHostSetting"), Some(&json!("value")));
    let saved = client.settings().host().update(&host).await.unwrap();

    assert_eq!(saved, host);
    assert_get_then_save(
        &server,
        "/api/v1/config/host",
        &Method::PUT,
        "/api/v1/config/host/1",
        &body,
    );
}

#[tokio::test]
async fn ui_config_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({
        "id": 1,
        "firstDayOfWeek": 0,
        "theme": "auto",
        "futureUiSetting": true
    });
    respond_get_then_save(
        &server,
        "/api/v1/config/ui",
        Method::PUT,
        "/api/v1/config/ui/{id}",
        &body,
    );
    let client = client_for(&server);

    let ui = client.settings().ui().get().await.unwrap();
    assert_eq!(ui.extra.get("futureUiSetting"), Some(&json!(true)));
    let saved = client.settings().ui().update(&ui).await.unwrap();

    assert_eq!(saved, ui);
    assert_get_then_save(
        &server,
        "/api/v1/config/ui",
        &Method::PUT,
        "/api/v1/config/ui/1",
        &body,
    );
}

#[tokio::test]
async fn download_client_config_update_sends_back_unknown_fields() {
    let server = InMemory::new();
    let body = json!({"id": 1, "futureDownloadClientSetting": "value"});
    respond_get_then_save(
        &server,
        "/api/v1/config/downloadclient",
        Method::PUT,
        "/api/v1/config/downloadclient/{id}",
        &body,
    );
    let client = client_for(&server);

    let config = client.settings().download_clients().get().await.unwrap();
    assert_eq!(
        config.extra.get("futureDownloadClientSetting"),
        Some(&json!("value"))
    );
    let saved = client
        .settings()
        .download_clients()
        .update(&config)
        .await
        .unwrap();

    assert_eq!(saved, config);
    assert_get_then_save(
        &server,
        "/api/v1/config/downloadclient",
        &Method::PUT,
        "/api/v1/config/downloadclient/1",
        &body,
    );
}
