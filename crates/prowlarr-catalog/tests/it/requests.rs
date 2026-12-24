//! The exact requests of every catalogue operation, tested once here: the
//! typed parameters of each operation send exactly this method, route, query
//! and body, and its handler returns the response unmasked.
//!
//! The adapters' tests cover only how argv or JSON become these parameters,
//! and how the output renders.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "fixtures are known values; a bad one must fail the test"
)]

use std::collections::BTreeSet;
use std::time::Duration;

use jiff::Timestamp;
use prowlarr_catalog::ops::providers::{
    Action, AnyBulk, AnyProvider, BulkDelete, BulkDeleteProviders, BulkEditProviders, BulkFamily,
    BulkUpdate, Create, CreateProvider, Delete, DeleteProvider, Family, Get, GetProvider,
    GetProviderSchema, List, ListProviders, ProviderId, ProviderKind, RunProviderAction, Schema,
    Test, TestAll, TestAllProviders, TestProvider, Update, UpdateProvider,
};
use prowlarr_catalog::ops::{
    app_profiles, applications, commands, history, indexers, logs, releases, system, tags,
};
use prowlarr_catalog::{Operation, Visitor, visit};
use prowlarr_core::client::{AllowedCommand, ApplicationSyncRequest};
use prowlarr_core::models::{
    AppProfile, AppProfileId, Application, CategoryId, CommandId, DownloadClient, DownloadProtocol,
    HistoryEventFilter, HistoryLimit, Indexer, IndexerId, IndexerProxy, Notification, Offset, Page,
    PageSize, Release, SearchLimit, SearchType, SortDirection, TagId, TaskId, TriageHistoryLimit,
};
use prowlarr_core::{
    ApplicationSyncCheckOptions, CommandWaitOptions, ForceSave, ForceTest, HistoryQuery,
    IndexerStatisticsQuery, IndexerTriageQuery, LogFileName, LogLevel, LogQuery, Method,
    SchemaFilter, SearchQuery,
};
use serde_json::{Value, json};

use crate::common::{Row, SENTINEL, call, row};

#[test]
fn every_catalogue_operation_has_a_request_row() {
    struct Ids(BTreeSet<&'static str>);
    impl Visitor for Ids {
        fn operation<O: Operation>(&mut self) {
            self.0.insert(O::SPEC.id);
        }
    }
    let mut catalogue = Ids(BTreeSet::new());
    visit(&mut catalogue);
    let covered = table().iter().map(|row| row.id).collect::<BTreeSet<_>>();

    let missing = catalogue.0.difference(&covered).collect::<Vec<_>>();
    let unknown = covered.difference(&catalogue.0).collect::<Vec<_>>();

    assert!(
        missing.is_empty(),
        "operations with no request row: {missing:?}"
    );
    assert!(unknown.is_empty(), "rows for no operation: {unknown:?}");
}

#[tokio::test(start_paused = true)]
async fn every_row_sends_exactly_its_requests_and_returns_its_output() {
    let mut failures = Vec::new();
    for row in table() {
        let id = row.id;
        if let Err(failure) = row.run().await {
            failures.push(format!("{id}: {failure}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

pub(crate) fn table() -> Vec<Row> {
    [
        system_rows(),
        release_rows(),
        provider_rows::<Indexer>(),
        bulk_rows::<Indexer>(),
        indexer_rows(),
        provider_rows::<IndexerProxy>(),
        provider_rows::<Application>(),
        bulk_rows::<Application>(),
        application_rows(),
        app_profile_rows(),
        provider_rows::<DownloadClient>(),
        bulk_rows::<DownloadClient>(),
        provider_rows::<Notification>(),
        kind_keyed_rows::<Indexer>(),
        kind_keyed_bulk_rows::<Indexer>(),
        kind_keyed_rows::<IndexerProxy>(),
        kind_keyed_rows::<Application>(),
        kind_keyed_bulk_rows::<Application>(),
        kind_keyed_rows::<DownloadClient>(),
        kind_keyed_bulk_rows::<DownloadClient>(),
        kind_keyed_rows::<Notification>(),
        tag_rows(),
        command_rows(),
        history_rows(),
        history_since_rows(),
        log_rows(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn timestamp(text: &str) -> Timestamp {
    text.parse().expect("valid timestamp")
}

fn wait() -> CommandWaitOptions {
    CommandWaitOptions::new(Duration::from_secs(1), Duration::from_secs(5)).expect("valid wait")
}

fn system_rows() -> Vec<Row> {
    let mut rows = system_read_rows();
    rows.extend(system_maintenance_rows());
    rows
}

fn system_read_rows() -> Vec<Row> {
    let status = json!({"appName": "Prowlarr", "version": "2.0.0", "urlBase": ""});
    let health = json!([{"source": "IndexerStatusCheck", "type": "warning", "message": "down"}]);
    let task = json!({"id": 3, "name": "Backup", "taskName": "Backup", "interval": 10080});
    let update = json!([{"version": "2.0.1", "branch": "master", "installed": false}]);
    vec![
        row::<system::Status>(
            || (),
            vec![
                call(
                    Method::GET,
                    "/api/v1/system/status",
                    "/api/v1/system/status",
                )
                .respond(&status),
            ],
        )
        .output(status.clone()),
        row::<system::Health>(
            || (),
            vec![call(Method::GET, "/api/v1/health", "/api/v1/health").respond(&health)],
        )
        .output(health.clone()),
        row::<system::HostConfig>(
            || (),
            vec![
                call(Method::GET, "/api/v1/config/host", "/api/v1/config/host")
                    .respond(&json!({"id": 1, "apiKey": SENTINEL})),
            ],
        )
        .at("/apiKey", json!(SENTINEL)),
        row::<system::Tasks>(
            || (),
            vec![
                call(Method::GET, "/api/v1/system/task", "/api/v1/system/task")
                    .respond(&json!([task])),
            ],
        )
        .output(json!([task])),
        row::<system::Task>(
            || TaskId::new(3).expect("positive"),
            vec![
                call(
                    Method::GET,
                    "/api/v1/system/task/{id}",
                    "/api/v1/system/task/3",
                )
                .respond(&task),
            ],
        )
        .output(task.clone()),
        row::<system::Updates>(
            || (),
            vec![call(Method::GET, "/api/v1/update", "/api/v1/update").respond(&update)],
        )
        .output(update.clone()),
        row::<system::Ping>(
            || (),
            vec![call(Method::GET, "/ping", "/ping").respond(&json!({"status": "OK"}))],
        )
        .output(json!({"status": "OK"})),
    ]
}

fn system_maintenance_rows() -> Vec<Row> {
    let backup = json!([{"id": 1, "name": "backup.zip", "type": "manual", "size": 10}]);
    vec![
        row::<system::Backups>(
            || (),
            vec![
                call(
                    Method::GET,
                    "/api/v1/system/backup",
                    "/api/v1/system/backup",
                )
                .respond(&backup),
            ],
        )
        .output(backup.clone()),
        row::<system::Restart>(
            || (),
            vec![
                call(
                    Method::POST,
                    "/api/v1/system/restart",
                    "/api/v1/system/restart",
                )
                .respond(&json!({"restarting": true})),
            ],
        )
        .output(
            json!({"operation": "system_restart", "systemIds": [], "count": 0, "queued": false}),
        ),
        row::<system::Shutdown>(
            || (),
            vec![
                call(
                    Method::POST,
                    "/api/v1/system/shutdown",
                    "/api/v1/system/shutdown",
                )
                .respond(&json!({"shuttingDown": true})),
            ],
        )
        .output(
            json!({"operation": "system_shutdown", "systemIds": [], "count": 0, "queued": false}),
        ),
    ]
}

fn release(guid: &str) -> Value {
    json!({
        "guid": guid,
        "title": format!("Release {guid}"),
        "indexerId": 7,
        "protocol": "torrent",
        "downloadUrl": format!("https://tracker.invalid/download?passkey={SENTINEL}"),
    })
}

fn decoded_release(guid: &str) -> Release {
    serde_json::from_value(release(guid)).expect("release decodes")
}

fn release_rows() -> Vec<Row> {
    let one = serde_json::to_value(decoded_release("one")).expect("serializes");
    let two = serde_json::to_value(decoded_release("two")).expect("serializes");
    vec![
        row::<releases::Search>(
            || {
                SearchQuery::default()
                    .limit(SearchLimit::new_const::<50>())
                    .offset(Offset::new_const::<5>())
                    .query("ubuntu")
                    .search_type(SearchType::Search)
                    .indexer(IndexerId::new(8).expect("positive"))
                    .indexer(IndexerId::new(7).expect("positive"))
                    .category(CategoryId::new(5000).expect("positive"))
                    .category(CategoryId::new(2000).expect("positive"))
            },
            vec![
                call(Method::GET, "/api/v1/search", "/api/v1/search")
                    .query(&[
                        ("query", "ubuntu"),
                        ("type", "search"),
                        ("indexerIds", "8"),
                        ("indexerIds", "7"),
                        ("categories", "5000"),
                        ("categories", "2000"),
                        ("limit", "50"),
                        ("offset", "5"),
                    ])
                    .respond(&json!([release("one")])),
            ],
        )
        .at(
            "/0/downloadUrl",
            json!(format!(
                "https://tracker.invalid/download?passkey={SENTINEL}"
            )),
        ),
        row::<releases::Grab>(
            || decoded_release("one"),
            vec![
                call(Method::POST, "/api/v1/search", "/api/v1/search")
                    .body(one.clone())
                    .respond(&release("one")),
            ],
        )
        .at("/guid", json!("one"))
        .keeps_the_sentinel(),
        row::<releases::GrabBulk>(
            || vec![decoded_release("one"), decoded_release("two")],
            vec![
                call(Method::POST, "/api/v1/search/bulk", "/api/v1/search/bulk")
                    .body(json!([one, two]))
                    .respond(&json!([release("one"), release("two")])),
            ],
        )
        .at("/1/guid", json!("two"))
        .keeps_the_sentinel(),
    ]
}

/// The wire routes, receipt names and `kind` of one provider family.
trait Wire: Family + Into<AnyProvider> {
    const WIRE_PATH: &'static str;
    const ROUTES: Routes;
    /// The receipt key of the ids and the operation-id prefix.
    const RECEIPT: (&'static str, &'static str);
    const KIND: ProviderKind;
}

/// A bulk body of a bulk-capable family, for the kind-keyed bulk operations.
trait BulkWire: Wire + BulkFamily {
    fn any_bulk(bulk: Self::Bulk) -> AnyBulk;
}

impl BulkWire for Indexer {
    fn any_bulk(bulk: Self::Bulk) -> AnyBulk {
        AnyBulk::Indexer(bulk)
    }
}

impl BulkWire for Application {
    fn any_bulk(bulk: Self::Bulk) -> AnyBulk {
        AnyBulk::Application(bulk)
    }
}

impl BulkWire for DownloadClient {
    fn any_bulk(bulk: Self::Bulk) -> AnyBulk {
        AnyBulk::DownloadClient(bulk)
    }
}

/// The route templates of one provider family.
struct Routes {
    collection: &'static str,
    item: &'static str,
    schema: &'static str,
    test: &'static str,
    test_all: &'static str,
    action: &'static str,
    bulk: &'static str,
}

impl Wire for Indexer {
    const WIRE_PATH: &'static str = "/api/v1/indexer";
    const ROUTES: Routes = Routes {
        collection: "/api/v1/indexer",
        item: "/api/v1/indexer/{id}",
        schema: "/api/v1/indexer/schema",
        test: "/api/v1/indexer/test",
        test_all: "/api/v1/indexer/testall",
        action: "/api/v1/indexer/action/{name}",
        bulk: "/api/v1/indexer/bulk",
    };
    const RECEIPT: (&'static str, &'static str) = ("indexerIds", "indexers");
    const KIND: ProviderKind = ProviderKind::Indexer;
}

impl Wire for IndexerProxy {
    const WIRE_PATH: &'static str = "/api/v1/indexerproxy";
    const ROUTES: Routes = Routes {
        collection: "/api/v1/indexerproxy",
        item: "/api/v1/indexerproxy/{id}",
        schema: "/api/v1/indexerproxy/schema",
        test: "/api/v1/indexerproxy/test",
        test_all: "/api/v1/indexerproxy/testall",
        action: "/api/v1/indexerproxy/action/{name}",
        bulk: "/api/v1/indexerproxy/bulk",
    };
    const RECEIPT: (&'static str, &'static str) = ("indexerProxyIds", "indexer_proxies");
    const KIND: ProviderKind = ProviderKind::IndexerProxy;
}

impl Wire for Application {
    const WIRE_PATH: &'static str = "/api/v1/applications";
    const ROUTES: Routes = Routes {
        collection: "/api/v1/applications",
        item: "/api/v1/applications/{id}",
        schema: "/api/v1/applications/schema",
        test: "/api/v1/applications/test",
        test_all: "/api/v1/applications/testall",
        action: "/api/v1/applications/action/{name}",
        bulk: "/api/v1/applications/bulk",
    };
    const RECEIPT: (&'static str, &'static str) = ("applicationIds", "applications");
    const KIND: ProviderKind = ProviderKind::Application;
}

impl Wire for DownloadClient {
    const WIRE_PATH: &'static str = "/api/v1/downloadclient";
    const ROUTES: Routes = Routes {
        collection: "/api/v1/downloadclient",
        item: "/api/v1/downloadclient/{id}",
        schema: "/api/v1/downloadclient/schema",
        test: "/api/v1/downloadclient/test",
        test_all: "/api/v1/downloadclient/testall",
        action: "/api/v1/downloadclient/action/{name}",
        bulk: "/api/v1/downloadclient/bulk",
    };
    const RECEIPT: (&'static str, &'static str) = ("downloadClientIds", "download_clients");
    const KIND: ProviderKind = ProviderKind::DownloadClient;
}

impl Wire for Notification {
    const WIRE_PATH: &'static str = "/api/v1/notification";
    const ROUTES: Routes = Routes {
        collection: "/api/v1/notification",
        item: "/api/v1/notification/{id}",
        schema: "/api/v1/notification/schema",
        test: "/api/v1/notification/test",
        test_all: "/api/v1/notification/testall",
        action: "/api/v1/notification/action/{name}",
        bulk: "/api/v1/notification/bulk",
    };
    const RECEIPT: (&'static str, &'static str) = ("notificationIds", "notifications");
    const KIND: ProviderKind = ProviderKind::Notification;
}

/// The receipt of family operation `verb` on `ids`.
fn receipt<K: Wire>(verb: &str, ids: &[i64]) -> Value {
    let (key, prefix) = K::RECEIPT;
    let mut receipt = json!({
        "operation": format!("{prefix}_{verb}"),
        "count": ids.len(),
        "queued": false,
    });
    receipt[key] = json!(ids);
    receipt
}

/// A provider; one not yet saved has no `id`.
fn provider(id: Option<i32>) -> Value {
    let mut provider = json!({
        "name": "Alpha",
        "implementation": "Shared",
        "implementationName": "Shared Name",
        "configContract": "SharedSettings",
        "fields": [{"name": "apiKey", "privacy": "apiKey", "value": SENTINEL}],
    });
    if let Some(id) = id {
        provider["id"] = json!(id);
    }
    provider
}

fn path<K: Wire>(suffix: &str) -> String {
    format!("{}{suffix}", K::WIRE_PATH)
}

fn body<K: Wire>(id: Option<i32>) -> K {
    serde_json::from_value(provider(id)).expect("provider decodes")
}

fn wire<K: Wire>(value: &K) -> Value {
    serde_json::to_value(value).expect("provider serializes")
}

fn id<K: Wire>(id: &str) -> K::Id {
    id.parse().expect("positive id")
}

fn provider_rows<K: Wire>() -> Vec<Row> {
    let mut rows = provider_read_rows::<K>();
    rows.extend(provider_write_rows::<K>());
    rows
}

fn provider_read_rows<K: Wire>() -> Vec<Row> {
    let routes = K::ROUTES;
    vec![
        row::<List<K>>(
            || (),
            vec![
                call(Method::GET, routes.collection, path::<K>(""))
                    .respond(&json!([provider(Some(7))])),
            ],
        )
        .at("/0/fields/0/value", json!(SENTINEL)),
        row::<Get<K>>(
            || id::<K>("7"),
            vec![call(Method::GET, routes.item, path::<K>("/7")).respond(&provider(Some(7)))],
        )
        .at("/id", json!(7))
        .keeps_the_sentinel(),
        updates_keep_unknown_fields::<K>(),
        row::<Delete<K>>(
            || id::<K>("7"),
            vec![call(Method::DELETE, routes.item, path::<K>("/7"))],
        )
        .output(receipt::<K>("delete", &[7])),
        row::<Schema<K>>(
            || (),
            vec![
                call(Method::GET, routes.schema, path::<K>("/schema"))
                    .respond(&json!([provider(None)])),
            ],
        )
        .at("/0/implementation", json!("Shared"))
        .keeps_the_sentinel(),
        row::<TestAll<K>>(
            || (),
            vec![
                call(Method::POST, routes.test_all, path::<K>("/testall"))
                    .respond(&json!([{"id": 7, "isValid": true, "validationFailures": []}])),
            ],
        )
        .at("/0/isValid", json!(true)),
        row::<Action<K>>(
            || ("exactName".to_owned(), body::<K>(None)),
            vec![
                call(Method::POST, routes.action, path::<K>("/action/exactName"))
                    .body(wire(&body::<K>(None)))
                    .respond(&json!({"options": [{"value": format!("apikey={SENTINEL}")}]})),
            ],
        )
        .at("/options/0/value", json!(format!("apikey={SENTINEL}"))),
    ]
}

fn provider_write_rows<K: Wire>() -> Vec<Row> {
    let routes = K::ROUTES;
    let mut rows = Vec::new();
    for (force, value) in [(ForceSave::No, "false"), (ForceSave::Yes, "true")] {
        rows.push(row::<Create<K>>(
            move || (body::<K>(None), force),
            vec![
                call(Method::POST, routes.collection, path::<K>(""))
                    .query(&[("forceSave", value)])
                    .body(wire(&body::<K>(None)))
                    .status(201)
                    .respond(&provider(Some(9))),
            ],
        ));
        rows.push(row::<Update<K>>(
            move || (id::<K>("17"), body::<K>(Some(41)), force),
            vec![
                call(Method::PUT, routes.item, path::<K>("/17"))
                    .query(&[("forceSave", value)])
                    .body(wire(&body::<K>(Some(41))))
                    .status(202)
                    .respond(&provider(Some(17))),
            ],
        ));
    }
    for (force, value) in [(ForceTest::No, "false"), (ForceTest::Yes, "true")] {
        rows.push(
            row::<Test<K>>(
                move || (body::<K>(None), force),
                vec![
                    call(Method::POST, routes.test, path::<K>("/test"))
                        .query(&[("forceTest", value)])
                        .body(wire(&body::<K>(None)))
                        .status(400)
                        .respond(&json!([{"propertyName": "ApiKey", "errorMessage": format!("bad {SENTINEL}")}])),
                ],
            )
            .at("/isValid", json!(false))
            .keeps_the_sentinel(),
        );
    }
    rows
}

/// Top-level fields the model does not type, a credential among them, reach
/// the wire unchanged and come back unchanged.
fn updates_keep_unknown_fields<K: Wire>() -> Row {
    let unknown = json!({
        "id": 17,
        "name": "Updated",
        "implementation": "Cardigann",
        "futureProviderSetting": {"mode": "strict"},
        "apiKey": SENTINEL,
    });
    let params = unknown.clone();
    row::<Update<K>>(
        move || {
            (
                id::<K>("17"),
                serde_json::from_value(params).expect("provider decodes"),
                ForceSave::No,
            )
        },
        vec![
            call(Method::PUT, K::ROUTES.item, path::<K>("/17"))
                .query(&[("forceSave", "false")])
                .body(unknown.clone())
                .status(202)
                .respond(&unknown),
        ],
    )
    .at("/futureProviderSetting/mode", json!("strict"))
    .at("/apiKey", json!(SENTINEL))
}

fn bulk_rows<K: Wire + BulkFamily>() -> Vec<Row> {
    let update = json!({"ids": [7, 9], "enable": true});
    let delete = json!({"ids": [7, 9]});
    let decode =
        |value: &Value| -> K::Bulk { serde_json::from_value(value.clone()).expect("bulk decodes") };
    let sent = |value: &Value| serde_json::to_value(decode(value)).expect("bulk serializes");
    let update_params = decode(&update);
    let delete_params = decode(&delete);
    vec![
        row::<BulkUpdate<K>>(
            move || update_params,
            vec![
                call(Method::PUT, K::ROUTES.bulk, path::<K>("/bulk"))
                    .body(sent(&update))
                    .status(202)
                    .respond(&json!([provider(Some(7)), provider(Some(9))])),
            ],
        )
        .output(receipt::<K>("bulk_edit", &[7, 9])),
        row::<BulkDelete<K>>(
            move || delete_params,
            vec![call(Method::DELETE, K::ROUTES.bulk, path::<K>("/bulk")).body(sent(&delete))],
        )
        .output(receipt::<K>("bulk_delete", &[7, 9])),
    ]
}

fn provider_id(id: i32) -> ProviderId {
    ProviderId::new(id).expect("positive id")
}

fn any<K: Wire>(id: Option<i32>) -> AnyProvider {
    body::<K>(id).into()
}

/// The kind-keyed operations for family `K` send exactly the family's
/// requests.
fn kind_keyed_rows<K: Wire>() -> Vec<Row> {
    let mut rows = kind_keyed_read_rows::<K>();
    rows.extend(kind_keyed_write_rows::<K>());
    rows
}

fn kind_keyed_read_rows<K: Wire>() -> Vec<Row> {
    let routes = K::ROUTES;
    vec![
        row::<ListProviders>(
            || K::KIND,
            vec![
                call(Method::GET, routes.collection, path::<K>(""))
                    .respond(&json!([provider(Some(7))])),
            ],
        )
        .at("/0/id", json!(7))
        .keeps_the_sentinel(),
        row::<GetProvider>(
            || (K::KIND, provider_id(7)),
            vec![call(Method::GET, routes.item, path::<K>("/7")).respond(&provider(Some(7)))],
        )
        .at("/id", json!(7))
        .keeps_the_sentinel(),
        row::<GetProviderSchema>(
            || {
                (
                    K::KIND,
                    SchemaFilter::default().implementation("Shared"),
                    Page::new_const::<2>(),
                    PageSize::new_const::<1>(),
                )
            },
            vec![
                call(Method::GET, routes.schema, path::<K>("/schema")).respond(&json!([
                    {"implementation": "Shared"},
                    {"implementation": "Other"},
                    provider(None),
                ])),
            ],
        )
        .at("/page", json!(2))
        .at("/pageSize", json!(1))
        .at("/totalRecords", json!(2))
        .at("/records/0/implementation", json!("Shared"))
        .keeps_the_sentinel(),
    ]
}

fn kind_keyed_write_rows<K: Wire>() -> Vec<Row> {
    let routes = K::ROUTES;
    vec![
        row::<CreateProvider>(
            || (any::<K>(None), ForceSave::No),
            vec![
                call(Method::POST, routes.collection, path::<K>(""))
                    .query(&[("forceSave", "false")])
                    .body(wire(&body::<K>(None)))
                    .status(201)
                    .respond(&provider(Some(9))),
            ],
        )
        .at("/id", json!(9)),
        row::<UpdateProvider>(
            || (provider_id(17), any::<K>(Some(41)), ForceSave::Yes),
            vec![
                call(Method::PUT, routes.item, path::<K>("/17"))
                    .query(&[("forceSave", "true")])
                    .body(wire(&body::<K>(Some(41))))
                    .status(202)
                    .respond(&provider(Some(17))),
            ],
        )
        .at("/id", json!(17)),
        row::<DeleteProvider>(
            || (K::KIND, provider_id(7)),
            vec![call(Method::DELETE, routes.item, path::<K>("/7"))],
        )
        .output(receipt::<K>("delete", &[7])),
        row::<TestProvider>(
            || (any::<K>(None), ForceTest::Yes),
            vec![
                call(Method::POST, routes.test, path::<K>("/test"))
                    .query(&[("forceTest", "true")])
                    .body(wire(&body::<K>(None)))
                    .respond(&json!([])),
            ],
        )
        .at("/isValid", json!(true)),
        row::<TestAllProviders>(
            || K::KIND,
            vec![
                call(Method::POST, routes.test_all, path::<K>("/testall"))
                    .respond(&json!([{"id": 7, "isValid": true, "validationFailures": []}])),
            ],
        )
        .output(json!([{"id": 7, "isValid": true, "validationFailures": []}])),
        row::<RunProviderAction>(
            || ("exactName".to_owned(), any::<K>(None)),
            vec![
                call(Method::POST, routes.action, path::<K>("/action/exactName"))
                    .body(wire(&body::<K>(None)))
                    .respond(&json!({"options": [{"value": format!("apikey={SENTINEL}")}]})),
            ],
        )
        .at("/options/0/value", json!(format!("apikey={SENTINEL}"))),
    ]
}

/// The kind-keyed bulk operations for family `K` send exactly the family's
/// bulk requests.
fn kind_keyed_bulk_rows<K: BulkWire>() -> Vec<Row> {
    let update = json!({"ids": [7, 9], "enable": true});
    let delete = json!({"ids": [7, 9]});
    let decode =
        |value: &Value| -> K::Bulk { serde_json::from_value(value.clone()).expect("bulk decodes") };
    let sent = |value: &Value| serde_json::to_value(decode(value)).expect("bulk serializes");
    let update_params = K::any_bulk(decode(&update));
    let delete_params = K::any_bulk(decode(&delete));
    vec![
        row::<BulkEditProviders>(
            move || update_params,
            vec![
                call(Method::PUT, K::ROUTES.bulk, path::<K>("/bulk"))
                    .body(sent(&update))
                    .status(202)
                    .respond(&json!([provider(Some(7)), provider(Some(9))])),
            ],
        )
        .output(receipt::<K>("bulk_edit", &[7, 9])),
        row::<BulkDeleteProviders>(
            move || delete_params,
            vec![call(Method::DELETE, K::ROUTES.bulk, path::<K>("/bulk")).body(sent(&delete))],
        )
        .output(receipt::<K>("bulk_delete", &[7, 9])),
    ]
}

fn indexer_rows() -> Vec<Row> {
    let status = json!([{"id": 1, "indexerId": 7, "disabledTill": "2026-07-17T12:00:00Z"}]);
    let categories = json!([{"id": 2000, "name": "Movies", "subCategories": []}]);
    vec![
        row::<indexers::Status>(
            || (),
            vec![
                call(
                    Method::GET,
                    "/api/v1/indexerstatus",
                    "/api/v1/indexerstatus",
                )
                .respond(&status),
            ],
        )
        .output(status.clone()),
        row::<indexers::Categories>(
            || (),
            vec![
                call(
                    Method::GET,
                    "/api/v1/indexer/categories",
                    "/api/v1/indexer/categories",
                )
                .respond(&categories),
            ],
        )
        .output(categories.clone()),
        row::<indexers::Stats>(
            || {
                IndexerStatisticsQuery::default()
                    .start_date(timestamp("2026-07-01T00:00:00Z"))
                    .end_date(timestamp("2026-07-17T12:30:00Z"))
                    .indexer(IndexerId::new(8).expect("positive"))
                    .indexer(IndexerId::new(7).expect("positive"))
                    .protocol(DownloadProtocol::Torrent)
                    .protocol(DownloadProtocol::Usenet)
                    .tag(TagId::new(5).expect("positive"))
                    .tag(TagId::new(3).expect("positive"))
            },
            vec![
                call(Method::GET, "/api/v1/indexerstats", "/api/v1/indexerstats")
                    .query(&[
                        ("startDate", "2026-07-01T00:00:00+00:00"),
                        ("endDate", "2026-07-17T12:30:00+00:00"),
                        ("indexers", "8,7"),
                        ("protocols", "torrent,usenet"),
                        ("tags", "5,3"),
                    ])
                    .respond(&json!({"id": 1, "indexers": [], "userAgents": [], "hosts": []})),
            ],
        )
        .at("/id", json!(1)),
        triage_row(),
    ]
}

fn triage_row() -> Row {
    row::<indexers::Triage>(
        || {
            IndexerTriageQuery::new(timestamp("2026-07-17T12:00:00Z"))
                .history_limit(TriageHistoryLimit::new_const::<3>())
        },
        vec![
            call(Method::GET, "/api/v1/indexer", "/api/v1/indexer").respond(&json!([{
                "id": 7, "name": "Down", "enable": true, "protocol": "usenet",
                "fields": [{"name": "apiKey", "privacy": "apiKey", "value": SENTINEL}]
            }])),
            call(
                Method::GET,
                "/api/v1/indexerstatus",
                "/api/v1/indexerstatus",
            )
            .respond(&json!([{"id": 1, "indexerId": 7, "disabledTill": "2026-07-18T00:00:00Z"}])),
            call(Method::GET, "/api/v1/health", "/api/v1/health").respond(&json!([])),
            call(Method::GET, "/api/v1/indexerstats", "/api/v1/indexerstats")
                .query(&[
                    ("startDate", "2026-07-16T12:00:00+00:00"),
                    ("endDate", "2026-07-17T12:00:00+00:00"),
                ])
                .respond(&json!({"indexers": [], "userAgents": [], "hosts": []})),
            call(
                Method::GET,
                "/api/v1/history/indexer",
                "/api/v1/history/indexer",
            )
            .query(&[("indexerId", "7"), ("limit", "3")])
            .respond(&json!([])),
        ],
    )
    .at("/indexers/0/id", json!(7))
}

fn application(id: i32, tags: &[i32]) -> Value {
    json!({
        "id": id, "name": format!("App {id}"), "implementation": "Sonarr",
        "syncLevel": "fullSync", "tags": tags,
        "fields": [{"name": "apiKey", "privacy": "apiKey", "value": SENTINEL}]
    })
}

fn application_rows() -> Vec<Row> {
    let configuration = || {
        vec![
            call(Method::GET, "/api/v1/applications", "/api/v1/applications")
                .respond(&json!([application(1, &[])])),
            call(Method::GET, "/api/v1/indexer", "/api/v1/indexer")
                .respond(&json!([{"id": 10, "name": "Usenet", "enable": true, "tags": []}])),
            call(Method::GET, "/api/v1/tag/detail", "/api/v1/tag/detail").respond(&json!([])),
            call(
                Method::POST,
                "/api/v1/applications/testall",
                "/api/v1/applications/testall",
            )
            .respond(&json!([{"id": 1, "isValid": true, "validationFailures": []}])),
        ]
    };
    let mut rows = vec![
        row::<applications::SyncCheck>(ApplicationSyncCheckOptions::default, configuration())
            .at("/applications/0/eligibleIndexers/0/id", json!(10))
            .at("/sync", Value::Null),
    ];
    for force_sync in [true, false] {
        let mut calls = configuration();
        calls.push(
            call(Method::POST, "/api/v1/command", "/api/v1/command")
                .body(json!({"name": "ApplicationIndexerSync", "forceSync": force_sync}))
                .status(201)
                .respond(&json!({"id": 42, "name": "ApplicationIndexerSync", "status": "queued"})),
        );
        calls.push(
            call(Method::GET, "/api/v1/command/{id}", "/api/v1/command/42").respond(
                &json!({"id": 42, "name": "ApplicationIndexerSync", "status": "completed"}),
            ),
        );
        rows.push(
            row::<applications::SyncCheck>(
                move || ApplicationSyncCheckOptions {
                    sync: Some(ApplicationSyncRequest {
                        force_sync,
                        wait: wait(),
                    }),
                },
                calls,
            )
            .at("/sync/status", json!("completed")),
        );
    }
    rows
}

/// An app profile; one not yet saved has no `id`.
fn profile(id: Option<i32>) -> Value {
    let mut profile = json!({"name": "Standard", "enableRss": true, "minimumSeeders": 1});
    if let Some(id) = id {
        profile["id"] = json!(id);
    }
    profile
}

fn app_profile() -> AppProfile {
    serde_json::from_value(profile(None)).expect("decodes")
}

fn app_profile_rows() -> Vec<Row> {
    let wire = serde_json::to_value(app_profile()).expect("serializes");
    let id = |id| AppProfileId::new(id).expect("positive");
    vec![
        row::<app_profiles::List>(
            || (),
            vec![call(Method::GET, "/api/v1/appprofile", "/api/v1/appprofile").respond(&json!([profile(Some(7))]))],
        )
        .at("/0/id", json!(7)),
        row::<app_profiles::Get>(
            move || id(7),
            vec![call(Method::GET, "/api/v1/appprofile/{id}", "/api/v1/appprofile/7").respond(&profile(Some(7)))],
        )
        .at("/id", json!(7)),
        row::<app_profiles::Create>(
            app_profile,
            vec![
                call(Method::POST, "/api/v1/appprofile", "/api/v1/appprofile")
                    .body(wire.clone())
                    .status(201)
                    .respond(&profile(Some(9))),
            ],
        )
        .at("/id", json!(9)),
        row::<app_profiles::Update>(
            move || (id(17), app_profile()),
            vec![
                call(Method::PUT, "/api/v1/appprofile/{id}", "/api/v1/appprofile/17")
                    .body(wire)
                    .status(202)
                    .respond(&profile(Some(17))),
            ],
        )
        .at("/id", json!(17)),
        row::<app_profiles::Delete>(
            move || id(7),
            vec![call(Method::DELETE, "/api/v1/appprofile/{id}", "/api/v1/appprofile/7")],
        )
        .output(json!({"operation": "app_profiles_delete", "appProfileIds": [7], "count": 1, "queued": false})),
        row::<app_profiles::Schema>(
            || (),
            vec![
                call(Method::GET, "/api/v1/appprofile/schema", "/api/v1/appprofile/schema")
                    .respond(&profile(None)),
            ],
        )
        .at("/name", json!("Standard")),
    ]
}

fn tag_rows() -> Vec<Row> {
    let tag = json!({"id": 2, "label": "private"});
    let detail = json!({"id": 1, "label": "movies", "indexerIds": [4], "applicationIds": [], "indexerProxyIds": [], "notificationIds": []});
    let id = |id| TagId::new(id).expect("positive");
    vec![
        row::<tags::List>(
            || (),
            vec![call(Method::GET, "/api/v1/tag", "/api/v1/tag").respond(&json!([tag]))],
        )
        .output(json!([tag])),
        row::<tags::Get>(
            move || id(2),
            vec![call(Method::GET, "/api/v1/tag/{id}", "/api/v1/tag/2").respond(&tag)],
        )
        .output(tag.clone()),
        row::<tags::ListDetails>(
            || (),
            vec![
                call(Method::GET, "/api/v1/tag/detail", "/api/v1/tag/detail")
                    .respond(&json!([detail])),
            ],
        )
        .output(json!([detail])),
        row::<tags::GetDetails>(
            move || id(1),
            vec![
                call(
                    Method::GET,
                    "/api/v1/tag/detail/{id}",
                    "/api/v1/tag/detail/1",
                )
                .respond(&detail),
            ],
        )
        .output(detail.clone()),
    ]
}

fn command_rows() -> Vec<Row> {
    let mut rows = vec![
        row::<commands::Run>(
            || commands::RunCommand {
                command: AllowedCommand::Backup,
                wait: None,
            },
            vec![
                call(Method::POST, "/api/v1/command", "/api/v1/command")
                    .body(json!({"name": "Backup"}))
                    .status(201)
                    .respond(&json!({"id": 42, "name": "Backup", "status": "queued"})),
            ],
        )
        .output(
            json!({"operation": "commands_run", "commandIds": [42], "count": 1, "queued": true}),
        ),
    ];
    for (command, body) in [
        (AllowedCommand::CheckHealth, json!({"name": "CheckHealth"})),
        (
            AllowedCommand::IndexerDefinitionUpdate,
            json!({"name": "IndexerDefinitionUpdate"}),
        ),
        (
            AllowedCommand::CleanUpHistory,
            json!({"name": "CleanUpHistory"}),
        ),
        (
            AllowedCommand::ApplicationIndexerSync { force_sync: true },
            json!({"name": "ApplicationIndexerSync", "forceSync": true}),
        ),
    ] {
        let name = body["name"].clone();
        rows.push(
            row::<commands::Run>(
                move || commands::RunCommand {
                    command,
                    wait: None,
                },
                vec![
                    call(Method::POST, "/api/v1/command", "/api/v1/command")
                        .body(body)
                        .status(201)
                        .respond(&json!({"id": 42, "name": name, "status": "queued"})),
                ],
            )
            .at("/commandIds", json!([42])),
        );
    }
    rows.push(
        row::<commands::Run>(
            || commands::RunCommand {
                command: AllowedCommand::ApplicationIndexerSync { force_sync: false },
                wait: Some(wait()),
            },
            vec![
                call(Method::POST, "/api/v1/command", "/api/v1/command")
                    .body(json!({"name": "ApplicationIndexerSync", "forceSync": false}))
                    .status(201)
                    .respond(
                        &json!({"id": 42, "name": "ApplicationIndexerSync", "status": "queued"}),
                    ),
                call(Method::GET, "/api/v1/command/{id}", "/api/v1/command/42").respond(
                    &json!({"id": 42, "name": "ApplicationIndexerSync", "status": "completed"}),
                ),
            ],
        )
        .at("/status", json!("completed")),
    );
    rows.push(
        row::<commands::Get>(
            || CommandId::new(42).expect("positive"),
            vec![
                call(Method::GET, "/api/v1/command/{id}", "/api/v1/command/42")
                    .respond(&json!({"id": 42, "name": "Backup", "status": "started", "message": format!("apikey={SENTINEL}")})),
            ],
        )
        .at("/message", json!(format!("apikey={SENTINEL}"))),
    );
    rows
}

fn history_rows() -> Vec<Row> {
    let page = json!({"page": 2, "pageSize": 5, "totalRecords": 0, "records": []});
    let record =
        json!([{"id": 1, "indexerId": 4, "eventType": "releaseGrabbed", "successful": true}]);
    vec![
        row::<history::List>(
            || {
                HistoryQuery::default()
                    .page(Page::new_const::<2>())
                    .page_size(PageSize::new_const::<5>())
                    .sort_direction(SortDirection::Ascending)
                    .event_type(HistoryEventFilter::ReleaseGrabbed)
                    .event_type(HistoryEventFilter::IndexerQuery)
                    .successful(true)
                    .download_id("abc")
                    .indexer(IndexerId::new(4).expect("positive"))
            },
            vec![
                call(Method::GET, "/api/v1/history", "/api/v1/history")
                    .query(&[
                        ("page", "2"),
                        ("pageSize", "5"),
                        ("sortDirection", "ascending"),
                        ("eventType", "1"),
                        ("eventType", "2"),
                        ("successful", "true"),
                        ("downloadId", "abc"),
                        ("indexerIds", "4"),
                    ])
                    .respond(&page),
            ],
        )
        .output(page.clone()),
        row::<history::Indexer>(
            || history::IndexerParams {
                indexer_id: IndexerId::new(4).expect("positive"),
                limit: HistoryLimit::new_const::<25>(),
                event_type: Some(HistoryEventFilter::IndexerQuery),
            },
            vec![
                call(
                    Method::GET,
                    "/api/v1/history/indexer",
                    "/api/v1/history/indexer",
                )
                .query(&[
                    ("indexerId", "4"),
                    ("eventType", "indexerQuery"),
                    ("limit", "25"),
                ])
                .respond(&record),
            ],
        )
        .output(record.clone()),
    ]
}

/// The whole list the CLI prints, and the page of it the MCP tool returns.
fn history_since_rows() -> Vec<Row> {
    let record =
        json!([{"id": 1, "indexerId": 4, "eventType": "releaseGrabbed", "successful": true}]);
    vec![
        row::<history::Since>(
            || history::SinceParams {
                date: timestamp("2026-07-01T00:00:00Z"),
                event_type: Some(HistoryEventFilter::ReleaseGrabbed),
            },
            vec![
                call(
                    Method::GET,
                    "/api/v1/history/since",
                    "/api/v1/history/since",
                )
                .query(&[
                    ("date", "2026-07-01T00:00:00+00:00"),
                    ("eventType", "releaseGrabbed"),
                ])
                .respond(&record),
            ],
        )
        .output(record.clone()),
        row::<history::SincePage>(
            || {
                let since = history::SinceParams {
                    date: timestamp("2026-07-01T00:00:00Z"),
                    event_type: Some(HistoryEventFilter::ReleaseGrabbed),
                };
                (since, Page::new_const::<2>(), PageSize::new_const::<1>())
            },
            vec![
                call(
                    Method::GET,
                    "/api/v1/history/since",
                    "/api/v1/history/since",
                )
                .query(&[
                    ("date", "2026-07-01T00:00:00+00:00"),
                    ("eventType", "releaseGrabbed"),
                ])
                .respond(&json!([{"id": 1}, {"id": 2}, {"id": 3}])),
            ],
        )
        .output(json!({
            "page": 2,
            "pageSize": 1,
            "totalRecords": 3,
            "records": [{"id": 2}],
        })),
    ]
}

fn log_rows() -> Vec<Row> {
    let page = json!({"page": 2, "pageSize": 5, "totalRecords": 0, "records": []});
    let files = json!([{"filename": "prowlarr.txt", "lastWriteTime": "2026-07-17T12:00:00Z"}]);
    vec![
        row::<logs::List>(
            || {
                LogQuery::default()
                    .page(Page::new_const::<2>())
                    .page_size(PageSize::new_const::<5>())
                    .sort_direction(SortDirection::Ascending)
                    .level(LogLevel::Error)
            },
            vec![
                call(Method::GET, "/api/v1/log", "/api/v1/log")
                    .query(&[
                        ("page", "2"),
                        ("pageSize", "5"),
                        ("sortDirection", "ascending"),
                        ("level", "error"),
                    ])
                    .respond(&page),
            ],
        )
        .output(page.clone()),
        row::<logs::Files>(
            || (),
            vec![call(Method::GET, "/api/v1/log/file", "/api/v1/log/file").respond(&files)],
        )
        .output(files.clone()),
        row::<logs::File>(
            || LogFileName::new("prowlarr.txt").expect("valid name"),
            vec![
                call(
                    Method::GET,
                    "/api/v1/log/file/{filename}",
                    "/api/v1/log/file/prowlarr.txt",
                )
                .respond_text(format!("first line\nsecond apikey={SENTINEL}\nthird")),
            ],
        )
        .output(json!({
            "filename": "prowlarr.txt",
            "lines": ["first line", format!("second apikey={SENTINEL}"), "third"]
        })),
    ]
}
