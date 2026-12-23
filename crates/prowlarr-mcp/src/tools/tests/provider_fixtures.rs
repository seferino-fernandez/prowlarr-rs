//! Provider fixtures of every kind, shared by the kind-keyed tool tests.

use prowlarr_core::models::{Application, DownloadClient, Indexer, IndexerProxy, Notification};
use serde_json::{Value, json};

use prowlarr_catalog::ops::providers::{BulkFamily, Family as ProviderFamily};

pub(super) trait Fixture: ProviderFamily {
    /// The `kind` argument naming the family.
    const KIND: &'static str;
    /// The receipt key of the ids and the operation-id prefix.
    const EXPECTED_RECEIPT: (&'static str, &'static str);
    const EXPECTED_MODEL: &'static str;
    const SECRET: &'static str;
    fn resource(id: i32, name: &str, implementation: &str, implementation_name: &str) -> Value;
}

impl Fixture for Indexer {
    const KIND: &'static str = "indexer";
    const EXPECTED_RECEIPT: (&'static str, &'static str) = ("indexerIds", "indexers");
    const EXPECTED_MODEL: &'static str = "Indexer";
    const SECRET: &'static str = "sentinel-indexer-secret";
    fn resource(id: i32, name: &str, implementation: &str, implementation_name: &str) -> Value {
        indexer(id, name, implementation, implementation_name)
    }
}
impl Fixture for IndexerProxy {
    const KIND: &'static str = "indexer_proxy";
    const EXPECTED_RECEIPT: (&'static str, &'static str) = ("indexerProxyIds", "indexer_proxies");
    const EXPECTED_MODEL: &'static str = "IndexerProxy";
    const SECRET: &'static str = "sentinel-proxy-secret";
    fn resource(id: i32, name: &str, implementation: &str, implementation_name: &str) -> Value {
        indexer_proxy(id, name, implementation, implementation_name)
    }
}
impl Fixture for Application {
    const KIND: &'static str = "application";
    const EXPECTED_RECEIPT: (&'static str, &'static str) = ("applicationIds", "applications");
    const EXPECTED_MODEL: &'static str = "Application";
    const SECRET: &'static str = "sentinel-application-secret";
    fn resource(id: i32, name: &str, implementation: &str, implementation_name: &str) -> Value {
        application(id, name, implementation, implementation_name)
    }
}
impl Fixture for DownloadClient {
    const KIND: &'static str = "download_client";
    const EXPECTED_RECEIPT: (&'static str, &'static str) =
        ("downloadClientIds", "download_clients");
    const EXPECTED_MODEL: &'static str = "DownloadClient";
    const SECRET: &'static str = "sentinel-download-client-secret";
    fn resource(id: i32, name: &str, implementation: &str, implementation_name: &str) -> Value {
        download_client(id, name, implementation, implementation_name)
    }
}
impl Fixture for Notification {
    const KIND: &'static str = "notification";
    const EXPECTED_RECEIPT: (&'static str, &'static str) = ("notificationIds", "notifications");
    const EXPECTED_MODEL: &'static str = "Notification";
    const SECRET: &'static str = "sentinel-notification-secret";
    fn resource(id: i32, name: &str, implementation: &str, implementation_name: &str) -> Value {
        notification(id, name, implementation, implementation_name)
    }
}

pub(super) trait BulkFixture: Fixture + BulkFamily {
    const EXPECTED_BULK_MODEL: &'static str;
    fn bulk_update() -> Value;
}
impl BulkFixture for Indexer {
    const EXPECTED_BULK_MODEL: &'static str = "IndexerBulk";
    fn bulk_update() -> Value {
        json!({"ids": [9, 7], "tags": [4, 2], "applyTags": "add", "enable": false, "priority": 31})
    }
}
impl BulkFixture for Application {
    const EXPECTED_BULK_MODEL: &'static str = "ApplicationBulk";
    fn bulk_update() -> Value {
        json!({"ids": [9, 7], "tags": [4, 2], "applyTags": "add", "syncLevel": "addOnly"})
    }
}
impl BulkFixture for DownloadClient {
    const EXPECTED_BULK_MODEL: &'static str = "DownloadClientBulk";
    fn bulk_update() -> Value {
        json!({"ids": [9, 7], "tags": [4, 2], "applyTags": "add", "enable": false, "priority": 10})
    }
}

pub(super) fn indexer(
    id: i32,
    name: &str,
    implementation: &str,
    implementation_name: &str,
) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": implementation_name,
        "enable": true,
        "protocol": "usenet",
        "priority": 25,
        "tags": [2, 5],
        "fields": [{
            "name": "apiKey",
            "privacy": "apiKey",
            "value": "sentinel-indexer-secret"
        }],
        "presets": [{
            "name": "nested preset",
            "fields": [{
                "name": "password",
                "privacy": "password",
                "value": "sentinel-indexer-secret"
            }]
        }]
    })
}

pub(super) fn indexer_proxy(
    id: i32,
    name: &str,
    implementation: &str,
    implementation_name: &str,
) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": implementation_name,
        "configContract": format!("{implementation}Settings"),
        "onHealthIssue": true,
        "includeHealthWarnings": false,
        "fields": [{
            "name": "apiKey",
            "privacy": "apiKey",
            "value": "sentinel-proxy-secret"
        }],
        "presets": [{
            "name": "nested preset",
            "fields": [{
                "name": "password",
                "privacy": "password",
                "value": "sentinel-proxy-secret"
            }]
        }]
    })
}

pub(super) fn application(
    id: i32,
    name: &str,
    implementation: &str,
    implementation_name: &str,
) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": implementation_name,
        "configContract": format!("{implementation}Settings"),
        "syncLevel": "fullSync",
        "fields": [{
            "name": "apiKey",
            "privacy": "apiKey",
            "value": "sentinel-application-secret"
        }],
        "presets": [{
            "name": "nested preset",
            "fields": [{
                "name": "password",
                "privacy": "password",
                "value": "sentinel-application-secret"
            }]
        }]
    })
}

pub(super) fn download_client(
    id: i32,
    name: &str,
    implementation: &str,
    implementation_name: &str,
) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": implementation_name,
        "configContract": format!("{implementation}Settings"),
        "enable": true,
        "protocol": "usenet",
        "priority": 1,
        "supportsCategories": true,
        "tags": [],
        "fields": [
            {"name": "host", "value": "downloader.invalid"},
            {"name": "apiKey", "privacy": "apiKey", "value": "sentinel-download-client-secret"}
        ],
        "presets": [{
            "name": "nested preset",
            "fields": [{
                "name": "password",
                "privacy": "password",
                "value": "sentinel-download-client-secret"
            }]
        }]
    })
}

pub(super) fn notification(
    id: i32,
    name: &str,
    implementation: &str,
    implementation_name: &str,
) -> Value {
    json!({
        "id": id,
        "name": name,
        "implementation": implementation,
        "implementationName": implementation_name,
        "configContract": format!("{implementation}Settings"),
        "onGrab": true,
        "onHealthIssue": true,
        "onHealthRestored": false,
        "onApplicationUpdate": true,
        "supportsOnGrab": true,
        "supportsOnHealthIssue": true,
        "supportsOnHealthRestored": true,
        "supportsOnApplicationUpdate": true,
        "tags": [],
        "fields": [
            {"name": "deviceIds", "value": ["ujpah72o0sjAoRtnM0jc"]},
            {"name": "apiKey", "privacy": "apiKey", "value": "sentinel-notification-secret"}
        ],
        "presets": [{
            "name": "nested preset",
            "fields": [{
                "name": "apiKey",
                "privacy": "apiKey",
                "value": "sentinel-notification-secret"
            }]
        }]
    })
}
