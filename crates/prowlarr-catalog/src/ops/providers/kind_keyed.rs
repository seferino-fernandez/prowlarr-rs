//! The provider operations keyed by `kind`: one MCP tool per verb serves
//! every provider family by dispatching to that family's operation.

use prowlarr_core::models::{
    Application, ApplicationBulk, DownloadClient, DownloadClientBulk, Indexer, IndexerBulk,
    IndexerProxy, Notification, Page, PageSize, ProviderTestAllResult, ProviderTestResult,
    RecordPage,
};
use prowlarr_core::{ForceSave, ForceTest, ProwlarrClient, SchemaFilter};
use serde::{Deserialize, Deserializer, Serialize};

#[cfg(feature = "mcp")]
use super::Schema;
use super::family::Family;
use super::macros::kind_spec;
use super::{Action, BulkDelete, BulkUpdate, Create, Delete, Get, List, Test, TestAll, Update};
use crate::operation::describe_action;
use crate::{Operation, Policy, Receipt, Spec};

/// Declares a closed set of provider kinds from one list of wire names: the
/// enum and its serde names, [`ALL`](ProviderKind::ALL), `as_str`, and the
/// inline JSON Schema enum, so the names cannot drift apart.
macro_rules! provider_kinds {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident => $wire:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
        pub enum $name {
            $($(#[$variant_meta])* #[serde(rename = $wire)] $variant),+
        }

        impl $name {
            /// Every kind, in the order the tool descriptions list them.
            pub const ALL: [$name; [$($name::$variant),+].len()] = [$($name::$variant),+];

            /// The kind as the `kind` argument spells it.
            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self {
                    $($name::$variant => $wire),+
                }
            }
        }

        /// Advertises the closed set of kinds inline, so a client can reject
        /// an unknown kind before any request is sent.
        #[cfg(feature = "mcp")]
        impl schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(stringify!($name))
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                let names = Self::ALL.map(Self::as_str);
                schemars::json_schema!({ "type": "string", "enum": names })
            }
        }
    };
}

provider_kinds! {
    /// A provider family, as the kind-keyed tools name it.
    ProviderKind {
        /// Indexers.
        Indexer => "indexer",
        /// Indexer proxies.
        IndexerProxy => "indexer_proxy",
        /// Downstream applications.
        Application => "application",
        /// Download clients.
        DownloadClient => "download_client",
        /// Notifications.
        Notification => "notification",
    }
}

provider_kinds! {
    /// A provider family with bulk update and delete.
    BulkProviderKind {
        /// Indexers.
        Indexer => "indexer",
        /// Downstream applications.
        Application => "application",
        /// Download clients.
        DownloadClient => "download_client",
    }
}

/// The positive persisted id of a provider of any kind; it becomes the
/// family's own id type once the kind is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "mcp", schemars(inline))]
pub struct ProviderId(#[cfg_attr(feature = "mcp", schemars(range(min = 1)))] i32);

impl ProviderId {
    /// Creates the id of a persisted provider.
    ///
    /// # Errors
    ///
    /// Returns [`prowlarr_core::Error::InvalidInput`] when `value` is zero or
    /// negative.
    pub fn new(value: i32) -> prowlarr_core::Result<Self> {
        if value <= 0 {
            return Err(prowlarr_core::Error::InvalidInput {
                field: "provider_id",
                message: "must be positive for an existing resource".to_string(),
            });
        }
        Ok(Self(value))
    }

    /// The positive integer id.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }

    /// The id as the family `K` types it.
    fn of<K: Family>(self) -> prowlarr_core::Result<K::Id> {
        K::id(self.0)
    }
}

impl<'de> Deserialize<'de> for ProviderId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(i32::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// Declares [`AnyProvider`] with one boxed variant per family, and the
/// conversion from each family's resource.
macro_rules! any_provider {
    ($($(#[$variant_meta:meta])* $variant:ident),+ $(,)?) => {
        /// One provider resource of any kind, serialized as the resource itself.
        #[derive(Debug, Serialize)]
        #[serde(untagged)]
        pub enum AnyProvider {
            $($(#[$variant_meta])* $variant(Box<$variant>)),+
        }

        $(
            impl From<$variant> for AnyProvider {
                fn from(resource: $variant) -> Self {
                    Self::$variant(Box::new(resource))
                }
            }
        )+
    };
}

any_provider! {
    /// An indexer.
    Indexer,
    /// An indexer proxy.
    IndexerProxy,
    /// A downstream application.
    Application,
    /// A download client.
    DownloadClient,
    /// A notification.
    Notification,
}

/// One bulk body of a bulk-capable kind.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum AnyBulk {
    /// Selects indexers.
    Indexer(IndexerBulk),
    /// Selects downstream applications.
    Application(ApplicationBulk),
    /// Selects download clients.
    DownloadClient(DownloadClientBulk),
}

/// Runs `$body` with the type alias `$K` naming the family of `$kind`.
macro_rules! by_kind {
    ($kind:expr, $K:ident => $body:expr) => {
        match $kind {
            $crate::ops::providers::ProviderKind::Indexer => {
                type $K = prowlarr_core::models::Indexer;
                $body
            }
            $crate::ops::providers::ProviderKind::IndexerProxy => {
                type $K = prowlarr_core::models::IndexerProxy;
                $body
            }
            $crate::ops::providers::ProviderKind::Application => {
                type $K = prowlarr_core::models::Application;
                $body
            }
            $crate::ops::providers::ProviderKind::DownloadClient => {
                type $K = prowlarr_core::models::DownloadClient;
                $body
            }
            $crate::ops::providers::ProviderKind::Notification => {
                type $K = prowlarr_core::models::Notification;
                $body
            }
        }
    };
}

/// Runs `$body` with `$resource` bound to the unboxed resource and the type
/// alias `$K` naming its family.
macro_rules! by_resource {
    ($any:expr, $K:ident, $resource:ident => $body:expr) => {
        match $any {
            AnyProvider::Indexer($resource) => {
                type $K = prowlarr_core::models::Indexer;
                let $resource = *$resource;
                $body
            }
            AnyProvider::IndexerProxy($resource) => {
                type $K = prowlarr_core::models::IndexerProxy;
                let $resource = *$resource;
                $body
            }
            AnyProvider::Application($resource) => {
                type $K = prowlarr_core::models::Application;
                let $resource = *$resource;
                $body
            }
            AnyProvider::DownloadClient($resource) => {
                type $K = prowlarr_core::models::DownloadClient;
                let $resource = *$resource;
                $body
            }
            AnyProvider::Notification($resource) => {
                type $K = prowlarr_core::models::Notification;
                let $resource = *$resource;
                $body
            }
        }
    };
}

/// Runs `$body` with `$bulk` bound to the bulk body and the type alias `$K`
/// naming its family.
macro_rules! by_bulk {
    ($any:expr, $K:ident, $bulk:ident => $body:expr) => {
        match $any {
            AnyBulk::Indexer($bulk) => {
                type $K = prowlarr_core::models::Indexer;
                $body
            }
            AnyBulk::Application($bulk) => {
                type $K = prowlarr_core::models::Application;
                $body
            }
            AnyBulk::DownloadClient($bulk) => {
                type $K = prowlarr_core::models::DownloadClient;
                $body
            }
        }
    };
}

#[cfg(feature = "mcp")]
pub(super) use by_kind;

/// The sentence every kind-keyed tool's description ends with: the kinds it
/// accepts, and where to start a create.
#[cfg(feature = "mcp")]
pub(super) fn kinds_text(kinds: &[&str]) -> String {
    let quoted = kinds
        .iter()
        .map(|kind| format!("`{kind}`"))
        .collect::<Vec<_>>();
    let list = match quoted.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    };
    format!(
        " `kind` is one of {list}. Call `prowlarr_get_provider_schema` for the kind's templates before creating one."
    )
}

fn resources<K: Family>(resources: Vec<K>) -> Vec<AnyProvider>
where
    AnyProvider: From<K>,
{
    resources.into_iter().map(AnyProvider::from).collect()
}

fn test_results<K: Family>(
    results: Vec<ProviderTestAllResult<K::Id>>,
) -> Vec<ProviderTestAllResult<ProviderId>> {
    results
        .into_iter()
        .map(|result| ProviderTestAllResult {
            id: ProviderId(K::id_value(result.id)),
            is_valid: result.is_valid,
            failures: result.failures,
            extra: result.extra,
        })
        .collect()
}

/// Lists the configured providers of one kind.
pub struct ListProviders;

impl Operation for ListProviders {
    type Params = ProviderKind;
    type Output = Vec<AnyProvider>;
    const SPEC: Spec = kind_spec!(
        id: "providers_list",
        title: "List Prowlarr providers",
        policy: Policy::READ,
        name: "prowlarr_list_providers",
        description: "List configured providers of one kind as compact summaries (`id`, `name`, `implementation`, `enable`, `priority`, `tags`); set `verbose` for full resources.",
        kinds: ProviderKind,
        covers: [List<Indexer>, List<IndexerProxy>, List<Application>, List<DownloadClient>, List<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        kind: ProviderKind,
    ) -> prowlarr_core::Result<Self::Output> {
        by_kind!(kind, K => Ok(resources(List::<K>::call(client, ()).await?)))
    }
}

/// Shows one configured provider.
pub struct GetProvider;

impl Operation for GetProvider {
    type Params = (ProviderKind, ProviderId);
    type Output = AnyProvider;
    const SPEC: Spec = kind_spec!(
        id: "providers_get",
        title: "Get Prowlarr provider",
        policy: Policy::READ,
        name: "prowlarr_get_provider",
        description: "Get one configured provider of one kind by positive persisted `id`.",
        kinds: ProviderKind,
        covers: [Get<Indexer>, Get<IndexerProxy>, Get<Application>, Get<DownloadClient>, Get<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (kind, id): (ProviderKind, ProviderId),
    ) -> prowlarr_core::Result<AnyProvider> {
        by_kind!(kind, K => Ok(Get::<K>::call(client, id.of::<K>()?).await?.into()))
    }
}

/// Lists one page of the implementation templates of one kind.
pub struct GetProviderSchema;

impl Operation for GetProviderSchema {
    type Params = (ProviderKind, SchemaFilter, Page, PageSize);
    type Output = RecordPage<AnyProvider>;
    const SPEC: Spec = kind_spec!(
        id: "providers_schema",
        title: "Get Prowlarr provider schema",
        policy: Policy::READ,
        name: "prowlarr_get_provider_schema",
        description: "List one page of the supported implementation templates of one kind as compact summaries (`name`, `implementation`, `enable`, `priority`, `tags`) with `page`, `page_size` (default 25, at most 100) and `total_records`. Filter by `name`, any part of a template's names, or by exact `implementation`. Set `verbose` for the complete template to fill in for a create, once a filter has narrowed the list to the one you want: only a few complete templates fit in one result.",
        kinds: ProviderKind,
        covers: [Schema<Indexer>, Schema<IndexerProxy>, Schema<Application>, Schema<DownloadClient>, Schema<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (kind, filter, page, page_size): Self::Params,
    ) -> prowlarr_core::Result<Self::Output> {
        by_kind!(kind, K => {
            let templates = client
                .providers::<K>()
                .schemas_page(&filter, page, page_size)
                .await?;
            Ok(RecordPage {
                page,
                page_size,
                total_records: templates.total_records,
                records: resources(templates.records),
            })
        })
    }
}

/// Creates a provider from a complete document.
pub struct CreateProvider;

impl Operation for CreateProvider {
    type Params = (AnyProvider, ForceSave);
    type Output = AnyProvider;
    const SPEC: Spec = kind_spec!(
        id: "providers_create",
        title: "Create Prowlarr provider",
        policy: Policy::EXTERNAL_CREATE,
        name: "prowlarr_create_provider",
        description: "Create a provider of one kind from one complete typed `body`; validation may contact its external service. `force_save` defaults to false.",
        kinds: ProviderKind,
        covers: [Create<Indexer>, Create<IndexerProxy>, Create<Application>, Create<DownloadClient>, Create<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (body, force): (AnyProvider, ForceSave),
    ) -> prowlarr_core::Result<AnyProvider> {
        by_resource!(body, K, body => Ok(Create::<K>::call(client, (body, force)).await?.into()))
    }
}

/// Replaces one persisted provider with a complete body.
pub struct UpdateProvider;

impl Operation for UpdateProvider {
    type Params = (ProviderId, AnyProvider, ForceSave);
    type Output = AnyProvider;
    const SPEC: Spec = kind_spec!(
        id: "providers_update",
        title: "Update Prowlarr provider",
        policy: Policy::EXTERNAL_UPDATE,
        name: "prowlarr_update_provider",
        description: "Replace the provider of one kind that has the positive `id` with one complete typed `body`, which has the same `id` or none; validation may contact its external service. `force_save` defaults to false.",
        kinds: ProviderKind,
        covers: [Update<Indexer>, Update<IndexerProxy>, Update<Application>, Update<DownloadClient>, Update<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (id, body, force): (ProviderId, AnyProvider, ForceSave),
    ) -> prowlarr_core::Result<AnyProvider> {
        by_resource!(body, K, body => Ok(Update::<K>::call(client, (id.of::<K>()?, body, force)).await?.into()))
    }
}

/// Permanently deletes one provider.
pub struct DeleteProvider;

impl Operation for DeleteProvider {
    type Params = (ProviderKind, ProviderId);
    type Output = Receipt;
    const SPEC: Spec = kind_spec!(
        id: "providers_delete",
        title: "Delete Prowlarr provider",
        policy: Policy::EXTERNAL_DELETE,
        name: "prowlarr_delete_provider",
        description: "Permanently delete one provider of one kind by positive persisted `id`.",
        kinds: ProviderKind,
        covers: [Delete<Indexer>, Delete<IndexerProxy>, Delete<Application>, Delete<DownloadClient>, Delete<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (kind, id): (ProviderKind, ProviderId),
    ) -> prowlarr_core::Result<Receipt> {
        by_kind!(kind, K => Delete::<K>::call(client, id.of::<K>()?).await)
    }

    /// The action of the deleted kind, such as `delete Prowlarr indexer 7`.
    fn action((kind, id): &(ProviderKind, ProviderId)) -> String {
        let title = by_kind!(*kind, K => Delete::<K>::SPEC.title);
        describe_action(title, Some(&id.get().to_string()))
    }
}

/// Tests a candidate provider without saving it.
pub struct TestProvider;

impl Operation for TestProvider {
    type Params = (AnyProvider, ForceTest);
    type Output = ProviderTestResult;
    const SPEC: Spec = kind_spec!(
        id: "providers_test",
        title: "Test Prowlarr provider",
        policy: Policy::EXTERNAL_ACTION,
        name: "prowlarr_test_provider",
        description: "Test a complete candidate provider `body` of one kind without saving it; the test may contact its external service, and a failed test is a structured result with `isValid` false. `force_test` defaults to false.",
        kinds: ProviderKind,
        covers: [Test<Indexer>, Test<IndexerProxy>, Test<Application>, Test<DownloadClient>, Test<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (body, force): (AnyProvider, ForceTest),
    ) -> prowlarr_core::Result<ProviderTestResult> {
        by_resource!(body, K, body => Test::<K>::call(client, (body, force)).await)
    }
}

/// Tests every saved provider of one kind.
pub struct TestAllProviders;

impl Operation for TestAllProviders {
    type Params = ProviderKind;
    type Output = Vec<ProviderTestAllResult<ProviderId>>;
    const SPEC: Spec = kind_spec!(
        id: "providers_test_all",
        title: "Test all Prowlarr providers",
        policy: Policy::EXTERNAL_ACTION,
        name: "prowlarr_test_all_providers",
        description: "Test every saved provider of one kind against its external service; failed tests are structured results with `isValid` false.",
        kinds: ProviderKind,
        covers: [TestAll<Indexer>, TestAll<IndexerProxy>, TestAll<Application>, TestAll<DownloadClient>, TestAll<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        kind: ProviderKind,
    ) -> prowlarr_core::Result<Self::Output> {
        by_kind!(kind, K => Ok(test_results::<K>(TestAll::<K>::call(client, ()).await?)))
    }
}

/// Runs an exact named implementation action.
pub struct RunProviderAction;

impl Operation for RunProviderAction {
    type Params = (String, AnyProvider);
    type Output = serde_json::Value;
    const SPEC: Spec = kind_spec!(
        id: "providers_action",
        title: "Run Prowlarr provider action",
        policy: Policy::EXTERNAL_ACTION,
        name: "prowlarr_run_provider_action",
        description: "Run exact action `name` with one complete provider `body` of one kind; the action may contact its external service and returns opaque JSON.",
        kinds: ProviderKind,
        covers: [Action<Indexer>, Action<IndexerProxy>, Action<Application>, Action<DownloadClient>, Action<Notification>],
    );

    async fn call(
        client: &ProwlarrClient,
        (name, body): (String, AnyProvider),
    ) -> prowlarr_core::Result<serde_json::Value> {
        by_resource!(body, K, body => Action::<K>::call(client, (name, body)).await)
    }
}

/// Updates selected providers of a bulk-capable kind.
pub struct BulkEditProviders;

impl Operation for BulkEditProviders {
    type Params = AnyBulk;
    type Output = Vec<AnyProvider>;
    const SPEC: Spec = kind_spec!(
        id: "providers_bulk_edit",
        title: "Bulk update Prowlarr providers",
        policy: Policy::EXTERNAL_UPDATE,
        name: "prowlarr_bulk_edit_providers",
        description: "Update the providers of one kind selected by one complete bulk `body` (`IndexerBulk`, `ApplicationBulk` or `DownloadClientBulk`); returns the updated providers as compact summaries, or as full resources with `verbose`.",
        kinds: BulkProviderKind,
        covers: [BulkUpdate<Indexer>, BulkUpdate<Application>, BulkUpdate<DownloadClient>],
    );

    async fn call(client: &ProwlarrClient, body: AnyBulk) -> prowlarr_core::Result<Self::Output> {
        by_bulk!(body, K, body => Ok(resources(BulkUpdate::<K>::call(client, body).await?)))
    }
}

/// Permanently deletes selected providers of a bulk-capable kind.
pub struct BulkDeleteProviders;

impl Operation for BulkDeleteProviders {
    type Params = AnyBulk;
    type Output = Receipt;
    const SPEC: Spec = kind_spec!(
        id: "providers_bulk_delete",
        title: "Bulk delete Prowlarr providers",
        policy: Policy::EXTERNAL_DELETE,
        name: "prowlarr_bulk_delete_providers",
        description: "Permanently delete the providers of one kind selected by one complete bulk `body` (`IndexerBulk`, `ApplicationBulk` or `DownloadClientBulk`).",
        kinds: BulkProviderKind,
        covers: [BulkDelete<Indexer>, BulkDelete<Application>, BulkDelete<DownloadClient>],
    );

    async fn call(client: &ProwlarrClient, body: AnyBulk) -> prowlarr_core::Result<Receipt> {
        by_bulk!(body, K, body => BulkDelete::<K>::call(client, body).await)
    }

    /// The action of the deleted kind, such as
    /// `bulk delete Prowlarr indexers 7, 8`.
    fn action(body: &AnyBulk) -> String {
        by_bulk!(body, K, body => BulkDelete::<K>::action(body))
    }
}
