//! Exercises the high-level system workflow.

use crate::common::client_for;
use prowlarr_core::error::TimeoutKind;
use prowlarr_core::models::{
    BackupId, BackupType, BackupUpload, HealthId, HostConfigId, RestartResult, ShutdownResult,
    TaskId, UnknownFields,
};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Error, ExposeSecret, ForceSave, ForceTest, Method};
use serde_json::json;

/// Returns the one request `server` received.
fn only_request(server: &InMemory) -> PreparedRequest {
    let mut requests = server.requests();
    assert_eq!(requests.len(), 1, "{requests:?}");
    requests.remove(0)
}

/// Asserts that `request` is a `method` to `path` with no query or body,
/// under the ordinary request time limit.
fn assert_bare(request: &PreparedRequest, method: &Method, path: &str) {
    assert_eq!(request.method, *method);
    assert_eq!(request.path, path);
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(request.body, PreparedBody::None);
    assert_eq!(request.timeout, TimeoutKind::Request);
}

#[test]
fn constructing_all_curated_handles_performs_no_io() {
    let server = InMemory::new();
    let client = client_for(&server);

    let _system = client.system();
    let _search = client.search();
    let indexers = client.indexers();
    let _proxies = indexers.proxies();
    let applications = client.applications();
    let _profiles = applications.profiles();

    assert_eq!(server.requests(), Vec::<PreparedRequest>::new());
}

#[tokio::test]
async fn system_handle_delegates_status_and_health() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/status",
        200,
        &json!({ "appName": "Prowlarr" }),
    );
    server.respond_json(
        Method::GET,
        "/api/v1/health",
        200,
        &json!([{ "id": 7, "message": "healthy" }]),
    );
    let client = client_for(&server);

    let status = client.system().status().await.unwrap();
    let health = client.system().health().await.unwrap();

    let requests = server.requests();
    assert_eq!(requests.len(), 2);
    assert_bare(&requests[0], &Method::GET, "/api/v1/system/status");
    assert_bare(&requests[1], &Method::GET, "/api/v1/health");
    assert_eq!(status.app_name.as_deref(), Some("Prowlarr"));
    assert_eq!(health[0].id, Some(HealthId::new(7).unwrap()));
}

#[tokio::test]
async fn system_handle_reads_typed_host_config_with_a_single_get() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/config/host",
        200,
        &json!({
            "id": 1,
            "port": 9696,
            "username": "admin",
            "apiKey": "host-api-key",
            "allowedHosts": "prowlarr.example.invalid",
            "trustedNetworks": "10.0.0.0/8"
        }),
    );
    let client = client_for(&server);

    let host = client.settings().host().get().await.unwrap();

    assert_bare(&only_request(&server), &Method::GET, "/api/v1/config/host");
    assert_eq!(host.id, Some(HostConfigId::new(1).unwrap()));
    assert_eq!(host.port, Some(9696));
    assert_eq!(host.username.as_deref(), Some("admin"));
    assert_eq!(
        host.api_key.as_ref().map(ExposeSecret::expose_secret),
        Some("host-api-key")
    );
    assert_eq!(
        host.allowed_hosts.as_deref(),
        Some("prowlarr.example.invalid")
    );
    assert_eq!(host.trusted_networks.as_deref(), Some("10.0.0.0/8"));
}

fn task_response() -> serde_json::Value {
    json!({
        "id": 3,
        "name": "Check Health",
        "taskName": "CheckHealth",
        "interval": 360,
        "lastExecution": "2026-10-21T06:00:00Z",
        "lastStartTime": "2026-10-21T05:59:58Z",
        "nextExecution": "2026-10-21T12:00:00Z",
        "lastDuration": "00:00:01.5000000"
    })
}

#[tokio::test]
async fn system_handle_lists_scheduled_tasks_with_a_single_get() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/task",
        200,
        &json!([task_response()]),
    );
    let client = client_for(&server);

    let tasks = client.system().tasks().await.unwrap();

    assert_bare(&only_request(&server), &Method::GET, "/api/v1/system/task");
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].id, Some(TaskId::new(3).unwrap()));
    assert_eq!(tasks[0].task_name.clone().as_deref(), Some("CheckHealth"));
    assert_eq!(tasks[0].interval, Some(360));
    assert_eq!(
        tasks[0]
            .next_execution
            .map(|time| time.display_with_offset(jiff::tz::Offset::UTC).to_string()),
        Some("2026-10-21T12:00:00+00:00".to_string())
    );
    assert_eq!(tasks[0].last_duration.as_deref(), Some("00:00:01.5000000"));
}

#[tokio::test]
async fn system_handle_reads_one_scheduled_task_by_id_with_a_single_get() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/task/{id}",
        200,
        &task_response(),
    );
    let client = client_for(&server);

    let task = client.system().task(TaskId::new(3).unwrap()).await.unwrap();

    assert_bare(
        &only_request(&server),
        &Method::GET,
        "/api/v1/system/task/3",
    );
    assert_eq!(task.id, Some(TaskId::new(3).unwrap()));
    assert_eq!(task.name.as_deref(), Some("Check Health"));
    assert_eq!(
        task.last_execution
            .map(|time| time.display_with_offset(jiff::tz::Offset::UTC).to_string()),
        Some("2026-10-21T06:00:00+00:00".to_string())
    );
}

#[tokio::test]
async fn system_handle_lists_updates_with_installed_installable_and_latest_flags() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/update",
        200,
        &json!([
            {
                "version": "2.1.0.5200",
                "branch": "master",
                "releaseDate": "2026-10-15T00:00:00Z",
                "fileName": "Prowlarr.master.2.1.0.5200.linux-core-x64.tar.gz",
                "url": "https://prowlarr.servarr.com/v1/update/master/updatefile",
                "installed": false,
                "installable": true,
                "latest": true,
                "changes": { "new": ["Scheduled task reads"], "fixed": [] },
                "hash": "a1b2c3"
            },
            {
                "version": "2.0.5.5160",
                "branch": "master",
                "releaseDate": "2026-09-01T00:00:00Z",
                "installed": true,
                "installedOn": "2026-09-02T08:30:00Z",
                "installable": false,
                "latest": false
            }
        ]),
    );
    let client = client_for(&server);

    let updates = client.system().updates().await.unwrap();

    assert_bare(&only_request(&server), &Method::GET, "/api/v1/update");
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].version.clone().as_deref(), Some("2.1.0.5200"));
    assert_eq!(updates[0].installed, Some(false));
    assert_eq!(updates[0].installable, Some(true));
    assert_eq!(updates[0].latest, Some(true));
    assert_eq!(updates[1].installed, Some(true));
    assert_eq!(updates[1].latest, Some(false));
    assert!(updates[1].installed_on.is_some());
}

#[tokio::test]
async fn system_handle_pings_with_a_single_get() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/ping", 200, &json!({ "status": "OK" }));
    let client = client_for(&server);

    let ping = client.system().ping().await.unwrap();

    assert_bare(&only_request(&server), &Method::GET, "/ping");
    assert_eq!(ping.status.as_deref(), Some("OK"));
}

#[tokio::test]
async fn system_ping_reports_an_unhealthy_database_as_an_api_error() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/ping", 500, &json!({ "status": "Error" }));
    let client = client_for(&server);

    let error = client.system().ping().await.unwrap_err();

    assert_eq!(server.requests().len(), 1);
    assert!(
        matches!(error, Error::Api(ref api) if api.status() == 500),
        "{error:?}"
    );
}

#[tokio::test]
async fn system_handle_lists_backups_with_a_single_get() {
    let server = InMemory::new();
    server.respond_json(
        Method::GET,
        "/api/v1/system/backup",
        200,
        &json!([{
            "id": 12,
            "name": "prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
            "path": "/backup/scheduled/prowlarr_backup_v2.0.5.5160_2026.10.20_00.00.00.zip",
            "type": "scheduled",
            "size": 524_288,
            "time": "2026-10-20T00:00:00Z"
        }]),
    );
    let client = client_for(&server);

    let backups = client.system().backups().await.unwrap();

    assert_bare(
        &only_request(&server),
        &Method::GET,
        "/api/v1/system/backup",
    );
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0].id, Some(BackupId::new(12).unwrap()));
    assert_eq!(backups[0].r#type, Some(BackupType::Scheduled));
    assert_eq!(backups[0].size, Some(524_288));
    assert_eq!(
        backups[0]
            .time
            .map(|time| time.display_with_offset(jiff::tz::Offset::UTC).to_string()),
        Some("2026-10-20T00:00:00+00:00".to_string())
    );
}

#[tokio::test]
async fn system_handle_delegates_typed_restart_acknowledgement() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/system/restart",
        200,
        &json!({ "restarting": true }),
    );

    let result = client_for(&server).system().restart().await.unwrap();

    assert_bare(
        &only_request(&server),
        &Method::POST,
        "/api/v1/system/restart",
    );
    assert_eq!(
        result,
        RestartResult {
            restarting: true,
            extra: UnknownFields::default()
        }
    );
}

#[tokio::test]
async fn system_handle_delegates_typed_shutdown_acknowledgement() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/system/shutdown",
        200,
        &json!({ "shuttingDown": true }),
    );

    let result = client_for(&server).system().shutdown().await.unwrap();

    assert_bare(
        &only_request(&server),
        &Method::POST,
        "/api/v1/system/shutdown",
    );
    assert_eq!(
        result,
        ShutdownResult {
            shutting_down: true,
            extra: UnknownFields::default()
        }
    );
}

#[test]
fn explicit_force_modes_convert_to_readable_booleans() {
    assert!(!bool::from(ForceSave::No));
    assert!(bool::from(ForceSave::Yes));
    assert!(!bool::from(ForceTest::No));
    assert!(bool::from(ForceTest::Yes));
}

#[tokio::test]
async fn backup_delete_uses_typed_id_and_empty_decoder() {
    let server = InMemory::new();
    server.respond(Method::DELETE, "/api/v1/system/backup/{id}", 200, "");

    client_for(&server)
        .system()
        .delete_backup(BackupId::new(15).unwrap())
        .await
        .unwrap();

    assert_bare(
        &only_request(&server),
        &Method::DELETE,
        "/api/v1/system/backup/15",
    );
}

#[tokio::test]
async fn backup_restore_uses_typed_id_and_decodes_acknowledgement() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/system/backup/restore/{id}",
        200,
        &json!({ "restartRequired": true }),
    );

    let result = client_for(&server)
        .system()
        .restore_backup(BackupId::new(15).unwrap())
        .await
        .unwrap();

    let request = only_request(&server);
    assert_eq!(request.method, Method::POST);
    assert_eq!(request.path, "/api/v1/system/backup/restore/15");
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(request.body, PreparedBody::None);
    assert_eq!(request.timeout, TimeoutKind::Transfer);
    assert!(result.restart_required);
}

/// Asserts that `request` uploads `filename` as one multipart part to the
/// upload route, under the transfer time limit.
fn assert_backup_upload(request: &PreparedRequest, filename: &str) {
    assert_eq!(request.method, Method::POST);
    assert_eq!(request.route, "/api/v1/system/backup/restore/upload");
    assert_eq!(request.path, "/api/v1/system/backup/restore/upload");
    assert!(request.query.is_empty(), "{:?}", request.query);
    assert_eq!(
        request.body,
        PreparedBody::Multipart {
            filename: filename.to_string()
        }
    );
    assert_eq!(request.timeout, TimeoutKind::Transfer);
}

#[tokio::test]
async fn backup_restore_upload_sends_a_streamed_archive_as_one_named_part() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/system/backup/restore/upload",
        200,
        &json!({ "restartRequired": true }),
    );
    let stream = futures_util::stream::iter([
        Ok::<_, std::io::Error>(b"test-backup-".to_vec()),
        Ok::<_, std::io::Error>(b"bytes".to_vec()),
    ]);
    let upload = BackupUpload::new("backup.zip", reqwest::Body::wrap_stream(stream)).unwrap();

    let result = client_for(&server)
        .system()
        .upload_backup(upload)
        .await
        .unwrap();

    assert_backup_upload(&only_request(&server), "backup.zip");
    assert!(result.restart_required);
}

#[tokio::test]
async fn backup_upload_from_bytes_sends_a_buffered_archive_as_one_named_part() {
    let server = InMemory::new();
    server.respond_json(
        Method::POST,
        "/api/v1/system/backup/restore/upload",
        200,
        &json!({ "restartRequired": false }),
    );
    let upload = BackupUpload::from_bytes("backup.db", b"test-backup-bytes".to_vec()).unwrap();

    let result = client_for(&server)
        .system()
        .upload_backup(upload)
        .await
        .unwrap();

    assert_backup_upload(&only_request(&server), "backup.db");
    assert!(!result.restart_required);
}

#[test]
fn backup_upload_accepts_lowercase_xml_extension() {
    let upload = BackupUpload::from_bytes("backup.xml", Vec::new());

    upload.unwrap();
}

#[test]
fn backup_upload_rejects_invalid_filenames() {
    let invalid_filenames = [
        "",
        ".",
        "..",
        "folder/backup.zip",
        "folder\\backup.zip",
        "backup\n.zip",
        "BACKUP.ZIP",
        "backup.tar",
    ];

    for filename in invalid_filenames {
        let result = BackupUpload::from_bytes(filename, b"test-backup-bytes".to_vec());
        assert!(result.is_err(), "expected {filename:?} to be rejected");
    }
}

#[test]
fn backup_upload_debug_omits_archive_bytes() {
    let upload = BackupUpload::from_bytes("backup.zip", b"test-backup-bytes".to_vec()).unwrap();

    let debug = format!("{upload:?}");

    assert!(debug.contains("backup.zip"));
    assert!(debug.contains("[OMITTED]"));
    assert!(!debug.contains("test-backup-bytes"));
}
