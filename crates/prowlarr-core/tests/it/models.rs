//! Verifies public model serialization, deserialization, and schema contracts.

#![expect(
    clippy::unwrap_used,
    reason = "a fixture that fails to parse or round-trip must fail the test"
)]

use std::fmt::{Debug, Display};

use jiff::Timestamp;
use jiff::tz::Offset;
use prowlarr_core::Method;
use prowlarr_core::models::{
    ActionResult, ApiInfo, AppProfile, AppProfileId, Application, ApplicationBulk, ApplicationId,
    ApplicationSyncLevel, ApplyTags, AuthenticationRequiredType, AuthenticationType, Backup,
    BackupId, BackupType, BookSearchParam, CategoryId, CertificateValidationType, Command,
    CommandId, CommandName, CommandPriority, CommandStatus, CommandTrigger, CustomFilter,
    CustomFilterId, DatabaseType, DevelopmentConfig, DevelopmentConfigId, DownloadClient,
    DownloadClientBulk, DownloadClientCategory, DownloadClientConfig, DownloadClientConfigId,
    DownloadClientId, DownloadProtocol, FileSystemEntityType, FileSystemEntry, FileSystemResult,
    FileSystemType, Health, HealthCheckResult, HealthId, History, HistoryEventType, HistoryId,
    HistoryPage, HostConfig, HostConfigId, HostStatistics, Indexer, IndexerBulk, IndexerCapability,
    IndexerCategory, IndexerId, IndexerPrivacy, IndexerProxy, IndexerProxyId, IndexerStatistics,
    IndexerStats, IndexerStatsId, IndexerStatus, IndexerStatusId, Localization, LocalizationOption,
    Log, LogFile, LogFileId, LogId, LogPage, MovieSearchParam, MusicSearchParam, Notification,
    NotificationId, Ping, PrivacyLevel, ProviderActionResult, ProviderField, ProviderMessage,
    ProviderMessageType, ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure,
    ProxyType, Reference, Release, ReleaseId, RestartResult, RestoreResult, RuntimeMode,
    SearchParam, SearchType, SelectOption, ShutdownResult, SortDirection, SystemStatus, Tag,
    TagDetails, TagId, Task, TaskId, TvSearchParam, UiConfig, UiConfigId, Update, UpdateChanges,
    UpdateId, UpdateMechanism, UserAgentStatistics,
};
use prowlarr_core::testing::InMemory;
use prowlarr_core::{Error, ExposeSecret, LogLevel, SecretString};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::common::{client_for, fixture};

fn assert_model_contract<T>()
where
    T: Clone + Debug + Default + PartialEq + Serialize + DeserializeOwned,
{
}

fn assert_response_contract<T>()
where
    T: Clone + Debug + PartialEq + Serialize + DeserializeOwned,
{
}

#[test]
fn all_70_owned_schema_names_are_public() {
    assert_model_contract::<ApiInfo>();
    assert_model_contract::<AppProfile>();
    assert_model_contract::<ApplicationBulk>();
    assert_model_contract::<Application>();
    assert_model_contract::<ApplicationSyncLevel>();
    assert_model_contract::<ApplyTags>();
    assert_model_contract::<AuthenticationRequiredType>();
    assert_model_contract::<AuthenticationType>();
    assert_model_contract::<Backup>();
    assert_model_contract::<BackupType>();
    assert_model_contract::<BookSearchParam>();
    assert_model_contract::<CertificateValidationType>();
    assert_model_contract::<CommandName>();
    assert_model_contract::<CommandPriority>();
    assert_model_contract::<Command>();
    assert_model_contract::<CommandStatus>();
    assert_model_contract::<CommandTrigger>();
    assert_model_contract::<CustomFilter>();
    assert_model_contract::<DatabaseType>();
    assert_model_contract::<DevelopmentConfig>();
    assert_model_contract::<DownloadClientBulk>();
    assert_model_contract::<DownloadClientCategory>();
    assert_model_contract::<DownloadClientConfig>();
    assert_model_contract::<DownloadClient>();
    assert_model_contract::<DownloadProtocol>();
    assert_model_contract::<ProviderField>();
    assert_model_contract::<HealthCheckResult>();
    assert_model_contract::<Health>();
    assert_model_contract::<HistoryEventType>();
    assert_model_contract::<History>();
    assert_model_contract::<HistoryPage>();
    assert_model_contract::<HostConfig>();
    assert_model_contract::<HostStatistics>();
    assert_model_contract::<ActionResult>();
    assert_model_contract::<IndexerBulk>();
    assert_model_contract::<IndexerCapability>();
    assert_model_contract::<IndexerCategory>();
    assert_model_contract::<IndexerPrivacy>();
    assert_model_contract::<IndexerProxy>();
    assert_model_contract::<Indexer>();
    assert_model_contract::<IndexerStatistics>();
    assert_model_contract::<IndexerStats>();
    assert_model_contract::<IndexerStatus>();
    assert_model_contract::<LocalizationOption>();
    assert_model_contract::<LogFile>();
    assert_model_contract::<Log>();
    assert_model_contract::<LogPage>();
    assert_model_contract::<MovieSearchParam>();
    assert_model_contract::<MusicSearchParam>();
    assert_model_contract::<Notification>();
    assert_model_contract::<Ping>();
    assert_model_contract::<PrivacyLevel>();
    assert_model_contract::<ProviderMessage>();
    assert_model_contract::<ProviderMessageType>();
    assert_model_contract::<ProxyType>();
    assert_model_contract::<Release>();
    assert_model_contract::<RuntimeMode>();
    assert_model_contract::<SearchParam>();
    assert_model_contract::<SelectOption>();
    assert_model_contract::<SortDirection>();
    assert_model_contract::<SystemStatus>();
    assert_model_contract::<TagDetails>();
    assert_model_contract::<Tag>();
    assert_model_contract::<Task>();
    assert_model_contract::<TvSearchParam>();
    assert_model_contract::<UiConfig>();
    assert_model_contract::<UpdateChanges>();
    assert_model_contract::<UpdateMechanism>();
    assert_model_contract::<Update>();
    assert_model_contract::<UserAgentStatistics>();

    assert_response_contract::<ProviderActionResult>();
    assert_response_contract::<ProviderValidationFailure>();
    assert_response_contract::<ProviderTestResult>();
    assert_response_contract::<ProviderTestAllResult<IndexerId>>();
}

#[test]
fn representative_fixtures_preserve_wire_fields_and_utc_timestamps() {
    let indexer: Indexer = serde_json::from_value(fixture("indexer")).unwrap();
    let application: Application = serde_json::from_value(fixture("application")).unwrap();
    let release: Release = serde_json::from_value(fixture("release")).unwrap();
    let page: HistoryPage = serde_json::from_value(fixture("history_page")).unwrap();
    let statistics: IndexerStats = serde_json::from_value(fixture("indexer_stats")).unwrap();

    let added: Timestamp = indexer.added.unwrap();
    assert_eq!(
        added.display_with_offset(Offset::UTC).to_string(),
        "2026-07-15T19:20:30+00:00"
    );
    assert_eq!(indexer.id, Some(IndexerId::new(4).unwrap()));
    assert_eq!(application.sync_level, Some(ApplicationSyncLevel::FullSync));
    assert_eq!(release.publish_date.unwrap().as_second(), 1_752_607_800);

    let record = &page.records.as_ref().unwrap()[0];
    let data = record.data.as_ref().unwrap();
    assert_eq!(data["elapsedTime"], json!("215"));
    assert_eq!(data["successful"], json!("True"));
    assert_eq!(data["query"], json!("ubuntu"));
    let _: Timestamp = record.date.unwrap();

    let indexers = statistics.indexers.as_ref().unwrap();
    assert_eq!(indexers[0].number_of_queries, Some(12));

    let mut expected_indexer: Value = fixture("indexer");
    expected_indexer["added"] = json!("2026-07-15T19:20:30Z");
    assert_eq!(serde_json::to_value(indexer).unwrap(), expected_indexer);
    assert_eq!(
        serde_json::to_value(application).unwrap(),
        fixture("application")
    );
    assert_eq!(serde_json::to_value(release).unwrap(), fixture("release"));
    assert_eq!(serde_json::to_value(page).unwrap(), fixture("history_page"));
    assert_eq!(
        serde_json::to_value(statistics).unwrap(),
        fixture("indexer_stats")
    );
}

#[test]
fn action_result_is_the_closed_empty_object_from_the_snapshot() {
    let result: ActionResult = serde_json::from_value(json!({})).unwrap();
    assert_eq!(serde_json::to_value(result).unwrap(), json!({}));
    serde_json::from_value::<ActionResult>(json!({"unexpected": true})).unwrap_err();
}

#[test]
fn nullable_fields_read_null_and_missing_as_none() {
    let missing: Application = serde_json::from_value(json!({})).unwrap();
    let null: Application = serde_json::from_value(json!({"name": null})).unwrap();
    let present: Application = serde_json::from_value(json!({"name": "Sonarr"})).unwrap();

    assert_eq!(missing.name, None);
    assert_eq!(null.name, None);
    assert_eq!(present.name, Some("Sonarr".to_string()));
    assert_eq!(serde_json::to_value(missing).unwrap(), json!({}));
    assert_eq!(serde_json::to_value(null).unwrap(), json!({}));
    assert_eq!(
        serde_json::to_value(present).unwrap(),
        json!({"name": "Sonarr"})
    );
}

fn assert_wire_values<E>(wires: &[&str], as_str: fn(&E) -> &str)
where
    E: Debug + Display + PartialEq + Serialize + DeserializeOwned + std::str::FromStr,
    E::Err: Debug,
{
    for wire in wires {
        let parsed: E = wire.parse().unwrap();
        let decoded: E = serde_json::from_value(json!(wire)).unwrap();
        assert_eq!(parsed, decoded);
        assert_eq!(as_str(&parsed), *wire);
        assert_eq!(parsed.to_string(), *wire);
        assert_eq!(serde_json::to_value(&parsed).unwrap(), json!(wire));
    }
}

#[cfg(feature = "clap")]
fn assert_clap_values<E: clap::ValueEnum>(wires: &[&str], as_str: fn(&E) -> &str) {
    let variants = E::value_variants();
    assert_eq!(variants.iter().map(as_str).collect::<Vec<_>>(), wires);
    for variant in variants {
        let possible = variant.to_possible_value().unwrap();
        assert_eq!(possible.get_name(), as_str(variant));
    }
    assert!(E::from_str("brandNew", false).is_err());
}

/// Checks that each wire value round-trips through `as_str`, `Display`,
/// serde and `FromStr`, and, with `clap`, that the value variants are exactly
/// the known wire values.
macro_rules! check {
    ($enum:ty, $wires:expr) => {
        assert_wire_values::<$enum>($wires, <$enum>::as_str);
        #[cfg(feature = "clap")]
        assert_clap_values::<$enum>($wires, <$enum>::as_str);
    };
}

#[test]
fn provider_and_application_wire_enums_round_trip_as_str_display_serde_and_from_str() {
    check!(ApplicationSyncLevel, &["disabled", "addOnly", "fullSync"]);
    check!(ApplyTags, &["add", "remove", "replace"]);
    check!(DownloadProtocol, &["unknown", "usenet", "torrent"]);
    check!(IndexerPrivacy, &["public", "semiPrivate", "private"]);
    check!(PrivacyLevel, &["normal", "password", "apiKey", "userName"]);
    check!(ProviderMessageType, &["info", "warning", "error"]);
    check!(ProxyType, &["http", "socks4", "socks5"]);
}

#[test]
fn host_and_system_wire_enums_round_trip_as_str_display_serde_and_from_str() {
    check!(
        AuthenticationRequiredType,
        &["enabled", "disabledForLocalAddresses"]
    );
    check!(AuthenticationType, &["none", "basic", "forms", "external"]);
    check!(BackupType, &["scheduled", "manual", "update"]);
    check!(
        CertificateValidationType,
        &["enabled", "disabledForLocalAddresses", "disabled",]
    );
    check!(DatabaseType, &["sqLite", "postgreSQL"]);
    check!(HealthCheckResult, &["ok", "notice", "warning", "error"]);
    check!(RuntimeMode, &["console", "service", "tray"]);
    check!(
        UpdateMechanism,
        &["builtIn", "script", "external", "apt", "docker"]
    );
    check!(FileSystemEntityType, &["parent", "drive", "folder", "file"]);
    check!(
        LogLevel,
        &["fatal", "error", "warn", "info", "debug", "trace"]
    );
}

#[test]
fn command_and_history_wire_enums_round_trip_as_str_display_serde_and_from_str() {
    check!(CommandPriority, &["low", "normal", "high"]);
    check!(
        CommandStatus,
        &[
            "queued",
            "started",
            "completed",
            "failed",
            "aborted",
            "cancelled",
            "orphaned",
        ]
    );
    check!(CommandTrigger, &["unspecified", "manual", "scheduled"]);
    check!(
        HistoryEventType,
        &[
            "unknown",
            "releaseGrabbed",
            "indexerQuery",
            "indexerRss",
            "indexerAuth",
            "indexerInfo",
        ]
    );
    check!(SortDirection, &["default", "ascending", "descending"]);
}

#[test]
fn search_wire_enums_round_trip_as_str_display_serde_and_from_str() {
    check!(
        BookSearchParam,
        &["q", "title", "author", "publisher", "genre", "year"]
    );
    check!(
        MovieSearchParam,
        &[
            "q",
            "imdbId",
            "tmdbId",
            "imdbTitle",
            "imdbYear",
            "traktId",
            "genre",
            "doubanId",
            "year",
        ]
    );
    check!(
        MusicSearchParam,
        &["q", "album", "artist", "label", "year", "genre", "track",]
    );
    check!(SearchParam, &["q"]);
    check!(
        TvSearchParam,
        &[
            "q", "season", "ep", "imdbId", "tvdbId", "rId", "tvMazeId", "traktId", "tmdbId",
            "doubanId", "genre", "year",
        ]
    );
    check!(
        SearchType,
        &["search", "tvsearch", "movie", "music", "book"]
    );
}

#[test]
fn wire_enums_keep_unknown_values_and_closed_enums_reject_them() {
    assert_eq!(
        "brandNew".parse::<DownloadProtocol>().unwrap(),
        DownloadProtocol::Other("brandNew".to_string())
    );
    assert!(matches!(
        "bogus".parse::<ApplyTags>(),
        Err(Error::InvalidInput { .. })
    ));
    assert!(matches!(
        "bogus".parse::<LogLevel>(),
        Err(Error::InvalidInput { .. })
    ));
    assert!(matches!(
        "bogus".parse::<SearchType>(),
        Err(Error::InvalidInput { .. })
    ));
    #[cfg(feature = "clap")]
    assert!(
        clap::ValueEnum::to_possible_value(&DownloadProtocol::Other("brandNew".to_string()))
            .is_none()
    );
}

fn assert_enum_fallback<T>(other: fn(String) -> T)
where
    T: Debug + Display + PartialEq + Serialize + DeserializeOwned,
{
    let wire = "valueAddedUpstream";
    let decoded: T = serde_json::from_value(json!(wire)).unwrap();
    assert_eq!(decoded, other(wire.to_string()));
    assert_eq!(decoded.to_string(), wire);
    assert_eq!(serde_json::to_value(decoded).unwrap(), json!(wire));
}

#[test]
fn every_response_enum_keeps_an_unrecognized_value_and_sends_it_back() {
    assert_enum_fallback(ApplicationSyncLevel::Other);
    assert_enum_fallback(AuthenticationRequiredType::Other);
    assert_enum_fallback(AuthenticationType::Other);
    assert_enum_fallback(BackupType::Other);
    assert_enum_fallback(BookSearchParam::Other);
    assert_enum_fallback(CertificateValidationType::Other);
    assert_enum_fallback(CommandPriority::Other);
    assert_enum_fallback(CommandStatus::Other);
    assert_enum_fallback(CommandTrigger::Other);
    assert_enum_fallback(DatabaseType::Other);
    assert_enum_fallback(DownloadProtocol::Other);
    assert_enum_fallback(HealthCheckResult::Other);
    assert_enum_fallback(HistoryEventType::Other);
    assert_enum_fallback(IndexerPrivacy::Other);
    assert_enum_fallback(MovieSearchParam::Other);
    assert_enum_fallback(MusicSearchParam::Other);
    assert_enum_fallback(PrivacyLevel::Other);
    assert_enum_fallback(ProviderMessageType::Other);
    assert_enum_fallback(ProxyType::Other);
    assert_enum_fallback(RuntimeMode::Other);
    assert_enum_fallback(SearchParam::Other);
    assert_enum_fallback(SortDirection::Other);
    assert_enum_fallback(TvSearchParam::Other);
    assert_enum_fallback(UpdateMechanism::Other);

    let entity: FileSystemEntityType = serde_json::from_value(json!("symlink")).unwrap();
    assert_eq!(entity, FileSystemEntityType::Other("symlink".to_string()));
    assert_eq!(serde_json::to_value(entity).unwrap(), json!("symlink"));
}

#[test]
fn upstream_unknown_values_stay_distinct_from_unrecognized_values() {
    let unknown_protocol: DownloadProtocol = serde_json::from_value(json!("unknown")).unwrap();
    assert_eq!(unknown_protocol, DownloadProtocol::Unknown);
    let new_protocol: DownloadProtocol = serde_json::from_value(json!("ftp")).unwrap();
    assert_eq!(new_protocol, DownloadProtocol::Other("ftp".to_string()));

    let unknown_event: HistoryEventType = serde_json::from_value(json!("unknown")).unwrap();
    assert_eq!(unknown_event, HistoryEventType::Unknown);
    let new_event: HistoryEventType = serde_json::from_value(json!("indexerPurge")).unwrap();
    assert_eq!(
        new_event,
        HistoryEventType::Other("indexerPurge".to_string())
    );
}

#[test]
fn command_priorities_order_from_low_to_high() {
    assert!(CommandPriority::Low < CommandPriority::Normal);
    assert!(CommandPriority::Normal < CommandPriority::High);
    assert_eq!(CommandPriority::default(), CommandPriority::Normal);
}

#[test]
fn closed_request_enums_still_reject_unrecognized_values() {
    serde_json::from_value::<ApplyTags>(json!("merge")).unwrap_err();
}

#[test]
fn history_event_types_expose_pinned_numeric_codes() {
    assert_eq!(HistoryEventType::Unknown.code(), Some(0));
    assert_eq!(HistoryEventType::ReleaseGrabbed.code(), Some(1));
    assert_eq!(HistoryEventType::IndexerQuery.code(), Some(2));
    assert_eq!(HistoryEventType::IndexerRss.code(), Some(3));
    assert_eq!(HistoryEventType::IndexerAuth.code(), Some(4));
    assert_eq!(HistoryEventType::IndexerInfo.code(), Some(5));
    assert_eq!(
        HistoryEventType::Other("indexerPurge".to_string()).code(),
        None
    );
}

fn assert_id<T>(id: T, get: fn(T) -> i32, raw: i32)
where
    T: Copy + Debug + Display + Eq + Serialize + DeserializeOwned,
{
    assert_eq!(get(id), raw);
    assert_eq!(id.to_string(), raw.to_string());
    assert_eq!(serde_json::to_value(id).unwrap(), json!(raw));
    assert_eq!(serde_json::from_value::<T>(json!(raw)).unwrap(), id);
}

#[test]
fn domain_ids_are_positive_transparent_values() {
    assert_id(IndexerId::new(4).unwrap(), IndexerId::get, 4);
    assert_id(ApplicationId::new(5).unwrap(), ApplicationId::get, 5);
    assert_id(AppProfileId::new(6).unwrap(), AppProfileId::get, 6);
    assert_id(IndexerProxyId::new(7).unwrap(), IndexerProxyId::get, 7);
    assert_id(DownloadClientId::new(8).unwrap(), DownloadClientId::get, 8);
    assert_id(NotificationId::new(9).unwrap(), NotificationId::get, 9);
    assert_id(CustomFilterId::new(10).unwrap(), CustomFilterId::get, 10);
    assert_id(
        DevelopmentConfigId::new(11).unwrap(),
        DevelopmentConfigId::get,
        11,
    );
    assert_id(
        DownloadClientConfigId::new(12).unwrap(),
        DownloadClientConfigId::get,
        12,
    );
    assert_id(HostConfigId::new(13).unwrap(), HostConfigId::get, 13);
    assert_id(UiConfigId::new(14).unwrap(), UiConfigId::get, 14);
    assert_id(BackupId::new(15).unwrap(), BackupId::get, 15);
    assert_id(CommandId::new(16).unwrap(), CommandId::get, 16);
    assert_id(TagId::new(17).unwrap(), TagId::get, 17);
    assert_id(TaskId::new(18).unwrap(), TaskId::get, 18);
}

#[test]
fn domain_ids_reject_zero_and_negative_values() {
    for error in [
        IndexerId::new(0).unwrap_err(),
        ApplicationId::new(-1).unwrap_err(),
        AppProfileId::new(0).unwrap_err(),
        IndexerProxyId::new(i32::MIN).unwrap_err(),
        DownloadClientId::new(0).unwrap_err(),
        NotificationId::new(-9).unwrap_err(),
        CustomFilterId::new(0).unwrap_err(),
        DevelopmentConfigId::new(-11).unwrap_err(),
        DownloadClientConfigId::new(0).unwrap_err(),
        HostConfigId::new(-13).unwrap_err(),
        UiConfigId::new(0).unwrap_err(),
        BackupId::new(-15).unwrap_err(),
        CommandId::new(0).unwrap_err(),
        TagId::new(-17).unwrap_err(),
        TaskId::new(0).unwrap_err(),
    ] {
        assert!(matches!(error, Error::InvalidInput { .. }));
        assert!(error.to_string().contains("must be positive"));
    }
}

#[test]
fn domain_ids_reject_zero_and_negative_values_on_the_wire() {
    serde_json::from_value::<IndexerId>(json!(0)).unwrap_err();
    serde_json::from_value::<DownloadClientId>(json!(0)).unwrap_err();
    serde_json::from_value::<NotificationId>(json!(-1)).unwrap_err();
    serde_json::from_value::<CustomFilterId>(json!(0)).unwrap_err();
    serde_json::from_value::<DevelopmentConfigId>(json!(-1)).unwrap_err();
    serde_json::from_value::<DownloadClientConfigId>(json!(0)).unwrap_err();
    serde_json::from_value::<HostConfigId>(json!(-1)).unwrap_err();
    serde_json::from_value::<UiConfigId>(json!(0)).unwrap_err();
    serde_json::from_value::<BackupId>(json!(-1)).unwrap_err();
    serde_json::from_value::<CommandId>(json!(0)).unwrap_err();
    serde_json::from_value::<TagId>(json!(-1)).unwrap_err();
    serde_json::from_value::<TaskId>(json!(0)).unwrap_err();
}

#[test]
fn source_verified_filesystem_models_preserve_wire_shape() {
    let result: FileSystemResult = serde_json::from_value(json!({
        "parent": "/srv/",
        "directories": [{
            "type": "folder",
            "name": "downloads",
            "path": "/srv/downloads/",
            "extension": null,
            "size": 0,
            "lastModified": "2026-07-16T12:00:00Z"
        }],
        "files": [{
            "type": "file",
            "name": "sample.nzb",
            "path": "/srv/sample.nzb",
            "extension": ".nzb",
            "size": 42,
            "lastModified": null
        }]
    }))
    .unwrap();

    assert_eq!(result.parent.as_deref(), Some("/srv/"));
    assert_eq!(result.directories[0].r#type, FileSystemEntityType::Folder);
    assert_eq!(result.files[0].size, 42);
    assert_eq!(result.files[0].extension.as_deref(), Some(".nzb"));
    assert_eq!(
        serde_json::to_value(result).unwrap()["files"][0]["type"],
        json!("file")
    );
}

#[test]
fn filesystem_result_defaults_missing_collections_to_empty() {
    let result: FileSystemResult = serde_json::from_value(json!({"parent": null})).unwrap();
    assert_eq!(result.directories, [] as [FileSystemEntry; 0]);
    assert_eq!(result.files, [] as [FileSystemEntry; 0]);
}

#[test]
fn source_verified_lifecycle_results_use_camel_case() {
    let restore: RestoreResult = serde_json::from_value(json!({"restartRequired": true})).unwrap();
    let restart: RestartResult = serde_json::from_value(json!({"restarting": true})).unwrap();
    let shutdown: ShutdownResult = serde_json::from_value(json!({"shuttingDown": true})).unwrap();
    assert!(restore.restart_required);
    assert!(restart.restarting);
    assert!(shutdown.shutting_down);
}

#[test]
fn source_verified_localization_preserves_the_strings_dictionary() {
    let localization: Localization = serde_json::from_value(json!({
        "Strings": {"IndexerSearch": "Indexer Search", "Nested.Key": "Preserve Me"}
    }))
    .unwrap();
    assert_eq!(localization.strings["Nested.Key"], "Preserve Me");
    assert_eq!(
        serde_json::to_value(localization).unwrap(),
        json!({"Strings": {"IndexerSearch": "Indexer Search", "Nested.Key": "Preserve Me"}})
    );
}

#[test]
fn host_config_secrets_round_trip_but_debug_is_redacted() {
    const SECRET: &str = "test-host-secret";
    let config: HostConfig = serde_json::from_value(json!({
        "password": SECRET,
        "passwordConfirmation": SECRET,
        "apiKey": SECRET,
        "sslCertPassword": SECRET,
        "proxyPassword": SECRET
    }))
    .unwrap();
    assert_eq!(config.api_key.as_ref().unwrap().expose_secret(), SECRET);
    assert!(!format!("{config:?}").contains(SECRET));
    assert_eq!(
        serde_json::to_value(config).unwrap()["apiKey"],
        json!(SECRET)
    );
}

#[test]
fn host_config_allowed_hosts_and_trusted_networks_round_trip() {
    let wire = json!({
        "allowedHosts": "prowlarr.example.com,prowlarr.local",
        "trustedNetworks": "192.168.1.0/24"
    });
    let config: HostConfig = serde_json::from_value(wire.clone()).unwrap();

    assert_eq!(
        config.allowed_hosts,
        Some("prowlarr.example.com,prowlarr.local".to_string())
    );
    assert_eq!(config.trusted_networks, Some("192.168.1.0/24".to_string()));
    assert_eq!(serde_json::to_value(config).unwrap(), wire);
}

#[test]
fn system_status_decodes_is_containerized() {
    let status: SystemStatus =
        serde_json::from_value(json!({"isDocker": false, "isContainerized": true})).unwrap();

    assert_eq!(status.is_containerized, Some(true));
    assert_eq!(status.is_docker, Some(false));
}

#[test]
fn application_decodes_output_only_enable() {
    let application: Application =
        serde_json::from_value(json!({"syncLevel": "disabled", "enable": false})).unwrap();

    assert_eq!(application.enable, Some(false));
    assert_eq!(application.sync_level, Some(ApplicationSyncLevel::Disabled));
}

#[test]
fn saved_back_resources_keep_unknown_top_level_fields() {
    let wire = json!({"id": 3, "label": "movies", "futureTagSetting": {"color": "blue"}});
    let tag: Tag = serde_json::from_value(wire.clone()).unwrap();

    assert_eq!(tag.label, Some("movies".to_string()));
    assert_eq!(tag.extra.len(), 1);
    assert_eq!(
        tag.extra.get("futureTagSetting"),
        Some(&json!({"color": "blue"}))
    );
    assert_eq!(serde_json::to_value(&tag).unwrap(), wire);
    assert!(Tag::default().extra.is_empty());
}

#[test]
fn unknown_fields_debug_masks_credential_like_values() {
    let secret = "test-unknown-secret";
    let tag: Tag = serde_json::from_value(json!({"id": 3, "apiKey": secret})).unwrap();
    let indexer: Indexer = serde_json::from_value(json!({"id": 4, "apiKey": secret})).unwrap();

    for rendered in [format!("{tag:?}"), format!("{indexer:?}")] {
        assert!(!rendered.contains(secret), "{rendered}");
        assert!(rendered.contains("********"), "{rendered}");
    }
}

#[test]
fn host_config_secret_round_trips_and_compares_by_exposed_value() {
    let config = HostConfig {
        password: Some(SecretString::from("p")),
        ..HostConfig::default()
    };

    let wire = serde_json::to_value(&config).unwrap();
    assert_eq!(wire, json!({"password": "p"}));
    assert_eq!(serde_json::from_value::<HostConfig>(wire).unwrap(), config);
    assert_ne!(
        config,
        HostConfig {
            password: Some(SecretString::from("q")),
            ..HostConfig::default()
        }
    );

    let rendered = format!("{config:?}");
    assert!(rendered.contains("password: Some(********)"), "{rendered}");
    assert!(!rendered.contains("\"p\""), "{rendered}");
}

#[cfg(feature = "schema")]
#[test]
fn optional_schema_feature_covers_owned_models_and_ids() {
    fn assert_schema<T: schemars::JsonSchema>() {
        assert_ne!(
            serde_json::to_value(schemars::schema_for!(T)).unwrap(),
            Value::Null
        );
    }

    fn assert_positive_id_schema<T: schemars::JsonSchema>() {
        let schema = serde_json::to_value(schemars::schema_for!(T)).unwrap();
        assert_eq!(schema["minimum"], json!(1));
    }

    assert_schema::<Indexer>();
    assert_positive_id_schema::<IndexerId>();
    assert_positive_id_schema::<ApplicationId>();
    assert_positive_id_schema::<AppProfileId>();
    assert_positive_id_schema::<IndexerProxyId>();
    assert_positive_id_schema::<DownloadClientId>();
    assert_positive_id_schema::<NotificationId>();
    assert_positive_id_schema::<CustomFilterId>();
    assert_positive_id_schema::<DevelopmentConfigId>();
    assert_positive_id_schema::<DownloadClientConfigId>();
    assert_positive_id_schema::<HostConfigId>();
    assert_positive_id_schema::<UiConfigId>();
    assert_positive_id_schema::<BackupId>();
    assert_positive_id_schema::<CommandId>();
    assert_positive_id_schema::<TagId>();
    assert_positive_id_schema::<TaskId>();
    let category = serde_json::to_value(schemars::schema_for!(CategoryId)).unwrap();
    assert_eq!(category["minimum"], json!(0));
    let history = serde_json::to_value(schemars::schema_for!(History)).unwrap();
    assert_eq!(history["properties"]["indexerId"]["minimum"], json!(0));
    assert_schema::<FileSystemEntry>();
    assert_schema::<FileSystemResult>();
    assert_schema::<FileSystemEntityType>();
    assert_schema::<FileSystemType>();
    assert_schema::<RestoreResult>();
    assert_schema::<RestartResult>();
    assert_schema::<ShutdownResult>();

    let tag = serde_json::to_value(schemars::schema_for!(Tag)).unwrap();
    assert_eq!(tag["additionalProperties"], json!(true));
}

#[test]
fn bulk_ids_are_always_sent() {
    let body = IndexerBulk {
        ids: vec![],
        ..Default::default()
    };
    assert_eq!(serde_json::to_value(body).unwrap(), json!({"ids": []}));
}

/// Adds a property no model has to every object in `value`.
fn add_unmodelled_property(value: &mut Value, property: &str) {
    match value {
        Value::Object(object) => {
            for nested in object.values_mut() {
                add_unmodelled_property(nested, property);
            }
            object.insert("notModelled".to_string(), json!(property));
        }
        Value::Array(items) => {
            for item in items {
                add_unmodelled_property(item, property);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Asserts that `T` gives back `sample` unchanged with an unmodelled property
/// in each of its objects.
fn assert_keeps_everything<T: Serialize + DeserializeOwned>(mut sample: Value) {
    add_unmodelled_property(&mut sample, "kept");
    let model: T = serde_json::from_value(sample.clone()).unwrap();
    assert_eq!(
        serde_json::to_value(model).unwrap(),
        sample,
        "{}",
        std::any::type_name::<T>()
    );
}

/// A provider with every nested object the provider models share, and the
/// properties in `more`.
fn nested_provider(more: &Value) -> Value {
    let mut provider = json!({
        "fields": [{"name": "category", "selectOptions": [{"value": 1, "name": "Movies"}]}],
        "message": {"message": "Shutting down", "type": "warning"},
        "presets": [{"fields": [{"name": "host"}], "message": {"type": "info"}}],
    });
    provider
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    provider
}

fn nested_download_client() -> Value {
    nested_provider(&json!({
        "categories": [{"clientCategory": "movies", "categories": [2000]}]
    }))
}

fn nested_indexer() -> Value {
    nested_provider(&json!({
        "appProfileId": 0,
        "downloadClientId": 0,
        "capabilities": {
            "categories": [{"id": 0, "name": "Other", "subCategories": [{"id": 10}]}]
        },
        "status": {"indexerId": 0},
    }))
}

#[test]
fn response_models_give_back_everything_they_received() {
    assert_keeps_everything::<Application>(nested_provider(&json!({})));
    assert_keeps_everything::<DownloadClient>(nested_download_client());
    assert_keeps_everything::<Indexer>(nested_indexer());
    assert_keeps_everything::<IndexerProxy>(nested_provider(&json!({})));
    assert_keeps_everything::<Notification>(nested_provider(&json!({})));
    assert_keeps_everything::<Command>(json!({"body": {"trigger": "manual"}}));
    assert_keeps_everything::<HistoryPage>(
        json!({"records": [{"indexerId": 0, "data": {"query": null}}]}),
    );
    assert_keeps_everything::<LogPage>(json!({"records": [{"level": "info"}]}));
    assert_keeps_everything::<IndexerStats>(json!({
        "indexers": [{"indexerId": 0}], "userAgents": [{}], "hosts": [{}]
    }));
    assert_keeps_everything::<Release>(json!({
        "indexerId": 0, "downloadClientId": 0, "ageHours": 1.5, "categories": [{"id": 0}]
    }));
    assert_keeps_everything::<Update>(json!({"changes": {"new": ["one"], "fixed": []}}));
    assert_keeps_everything::<ProviderTestAllResult<IndexerId>>(json!({
        "id": 4,
        "isValid": false,
        "validationFailures": [{"propertyName": "Host", "errorMessage": "refused"}],
    }));
    let entry = json!({"type": "folder", "name": "etc", "path": "/etc", "size": 0});
    assert_keeps_everything::<FileSystemResult>(json!({"directories": [entry], "files": []}));
    assert_keeps_everything::<FileSystemType>(json!({"type": "file"}));
    assert_keeps_everything::<Localization>(json!({"Strings": {"Add": "Add"}}));
    assert_keeps_everything::<RestartResult>(json!({"restarting": true}));
    assert_keeps_everything::<RestoreResult>(json!({"restartRequired": true}));
    assert_keeps_everything::<ShutdownResult>(json!({"shuttingDown": true}));

    assert_keeps_everything::<ApiInfo>(json!({}));
    assert_keeps_everything::<AppProfile>(json!({}));
    assert_keeps_everything::<Backup>(json!({}));
    assert_keeps_everything::<CustomFilter>(json!({"filters": [{"key": "protocol"}]}));
    assert_keeps_everything::<DevelopmentConfig>(json!({}));
    assert_keeps_everything::<DownloadClientConfig>(json!({}));
    assert_keeps_everything::<Health>(json!({}));
    assert_keeps_everything::<HostConfig>(json!({}));
    assert_keeps_everything::<LocalizationOption>(json!({}));
    assert_keeps_everything::<LogFile>(json!({}));
    assert_keeps_everything::<Ping>(json!({}));
    assert_keeps_everything::<SystemStatus>(json!({}));
    assert_keeps_everything::<Tag>(json!({}));
    assert_keeps_everything::<TagDetails>(json!({}));
    assert_keeps_everything::<Task>(json!({}));
    assert_keeps_everything::<UiConfig>(json!({}));
}

#[test]
fn provider_debug_masks_unmodelled_properties_at_every_depth() {
    fn assert_masked<T: Debug + DeserializeOwned>(mut sample: Value) {
        const SUBMITTED: &str = "test-submitted-value";
        add_unmodelled_property(&mut sample, SUBMITTED);
        let rendered = format!("{:?}", serde_json::from_value::<T>(sample).unwrap());
        assert!(rendered.contains("notModelled"), "{rendered}");
        assert!(!rendered.contains(SUBMITTED), "{rendered}");
    }

    assert_masked::<Application>(nested_provider(&json!({})));
    assert_masked::<DownloadClient>(nested_download_client());
    assert_masked::<Indexer>(nested_indexer());
    assert_masked::<IndexerProxy>(nested_provider(&json!({})));
    assert_masked::<Notification>(nested_provider(&json!({})));
    assert_masked::<ProviderField>(json!({"selectOptions": [{"value": 1}]}));
}

#[test]
fn decimals_keep_every_digit() {
    for wire in [
        r#"{"ageHours":103.20024332133333}"#,
        r#"{"ageMinutes":1812.0145921716667}"#,
        r#"{"ageHours":2,"ageMinutes":120}"#,
        r#"{"ageHours":0}"#,
        r#"{"ageHours":-1.5}"#,
    ] {
        let release: Release = serde_json::from_str(wire).unwrap();
        assert_eq!(serde_json::to_string(&release).unwrap(), wire);
    }
}

#[test]
fn a_reference_is_zero_or_a_positive_id() {
    let reference = |value: Value| serde_json::from_value::<Reference<IndexerId>>(value);

    assert_eq!(reference(json!(0)).unwrap(), Reference::Unset);
    let id = IndexerId::new(4).unwrap();
    assert_eq!(reference(json!(4)).unwrap(), Reference::Id(id));
    assert_eq!(Reference::from(id).id(), Some(id));
    assert_eq!(Reference::<IndexerId>::Unset.id(), None);
    for invalid in [json!(-1), json!(null), json!("4")] {
        reference(invalid).unwrap_err();
    }
}

#[test]
fn category_zero_is_a_category() {
    assert_eq!(CategoryId::new(0).unwrap().get(), 0);
    assert_eq!("0".parse::<CategoryId>().unwrap().get(), 0);
    CategoryId::new(-1).unwrap_err();
    "-1".parse::<CategoryId>().unwrap_err();
}

#[test]
fn model_ids_read_zero_as_none() {
    let unsaved: Indexer = serde_json::from_value(json!({"id": 0})).unwrap();
    assert_eq!(unsaved.id, None);
    assert_eq!(serde_json::to_value(unsaved).unwrap(), json!({}));
    let saved: Indexer = serde_json::from_value(json!({"id": 4})).unwrap();
    assert_eq!(saved.id, Some(IndexerId::new(4).unwrap()));
    serde_json::from_value::<Indexer>(json!({"id": -1})).unwrap_err();

    let template: Indexer = serde_json::from_value(json!({
        "appProfileId": 0, "downloadClientId": 0
    }))
    .unwrap();
    assert_eq!(template.app_profile_id, Some(Reference::Unset));
    assert_eq!(template.download_client_id, Some(Reference::Unset));
    for id in [0, -1] {
        serde_json::from_value::<Indexer>(json!({"tags": [id]})).unwrap_err();
        serde_json::from_value::<IndexerBulk>(json!({"ids": [id]})).unwrap_err();
        serde_json::from_value::<ApplicationBulk>(json!({"ids": [id]})).unwrap_err();
        serde_json::from_value::<DownloadClientBulk>(json!({"ids": [id]})).unwrap_err();
    }
    // Prowlarr would accept each of these and change nothing.
    let refused = [
        serde_json::from_value::<IndexerBulk>(json!({"ids": [4], "enabled": false})).unwrap_err(),
        serde_json::from_value::<ApplicationBulk>(json!({"ids": [4], "enabled": 1})).unwrap_err(),
        serde_json::from_value::<DownloadClientBulk>(json!({"ids": [4], "enabled": 1}))
            .unwrap_err(),
    ];
    for error in refused {
        assert!(
            error.to_string().starts_with("unknown field `enabled`"),
            "{error}"
        );
    }
    serde_json::from_value::<IndexerBulk>(json!({"ids": [4], "appProfileId": 0})).unwrap_err();
    serde_json::from_value::<IndexerBulk>(json!({})).unwrap_err();
    serde_json::from_value::<IndexerBulk>(json!({"ids": null})).unwrap_err();
}

#[test]
fn ids_parse_from_str() {
    assert_eq!("42".parse::<IndexerId>().unwrap().get(), 42);
    for value in ["0", "-1", "x", "2147483648"] {
        assert!(matches!(
            value.parse::<IndexerId>(),
            Err(Error::InvalidInput { .. })
        ));
    }
}

fn assert_record_id<T, I>(id_of: fn(&T) -> Option<I>, new: fn(i32) -> prowlarr_core::Result<I>)
where
    T: DeserializeOwned,
    I: Debug + PartialEq,
{
    let unsaved: T = serde_json::from_value(json!({"id": 0})).unwrap();
    assert_eq!(id_of(&unsaved), None);
    let saved: T = serde_json::from_value(json!({"id": 5})).unwrap();
    assert_eq!(id_of(&saved), Some(new(5).unwrap()));
}

#[test]
fn record_ids_read_zero_as_none_and_positive_values_as_typed_ids() {
    assert_record_id(|record: &History| record.id, HistoryId::new);
    assert_record_id(|record: &Log| record.id, LogId::new);
    assert_record_id(|record: &LogFile| record.id, LogFileId::new);
    assert_record_id(|record: &Update| record.id, UpdateId::new);
    assert_record_id(|record: &Health| record.id, HealthId::new);
    assert_record_id(|record: &IndexerStatus| record.id, IndexerStatusId::new);
    assert_record_id(|record: &IndexerStats| record.id, IndexerStatsId::new);
    assert_record_id(|record: &Release| record.id, ReleaseId::new);
}

#[tokio::test]
async fn a_negative_record_id_is_a_deserialization_error_that_names_no_body_value() {
    let server = InMemory::new();
    server.respond_json(Method::GET, "/api/v1/health", 200, &json!([{"id": -73519}]));

    let error = client_for(&server).system().health().await.unwrap_err();

    assert!(matches!(error, Error::Deserialization { .. }), "{error:?}");
    let mut texts = vec![error.to_string(), format!("{error:?}")];
    let mut source = std::error::Error::source(&error);
    while let Some(cause) = source {
        texts.extend([cause.to_string(), format!("{cause:?}")]);
        source = cause.source();
    }
    for text in texts {
        assert!(!text.contains("73519"), "{text}");
    }
}
