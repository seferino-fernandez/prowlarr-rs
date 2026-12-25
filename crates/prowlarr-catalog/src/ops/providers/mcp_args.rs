//! The MCP face of the kind-keyed provider operations: inline bodies decoded
//! as the kind's model, compact summaries by default, and filtered pages of
//! schemas.

use prowlarr_core::models::{
    Application, DownloadClient, Indexer, IndexerProxy, Notification, Page, PageSize,
    ProviderTestAllResult, ProviderTestResult, RecordPage, TagId,
};
use prowlarr_core::{ForceSave, ForceTest, SchemaFilter};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::kind_keyed::{
    AnyBulk, AnyProvider, BulkDeleteProviders, BulkEditProviders, BulkProviderKind, CreateProvider,
    DeleteProvider, GetProvider, GetProviderSchema, ListProviders, ProviderId, ProviderKind,
    RunProviderAction, TestAllProviders, TestProvider, UpdateProvider, by_kind,
};
use super::{BulkFamily, Family};
use crate::mcp::views::Projection;
use crate::mcp::{Items, McpOperation, OpaqueResult, decode_body};
use crate::{Failure, Receipt};

/// The compact view of a provider of any kind.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProviderSummary {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    implementation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    enable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tags: Option<Vec<TagId>>,
}

// The full resource is advertised as an open object: its shape depends on
// the kind. It says so with `additionalProperties`, because the MCP server
// closes every object that does not, which would allow only `{}`.
impl JsonSchema for AnyProvider {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        std::borrow::Cow::Borrowed("AnyProvider")
    }

    fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "type": "object", "additionalProperties": true })
    }
}

/// A provider as its compact summary, or whole.
type ProviderView = Projection<ProviderSummary, AnyProvider>;

macro_rules! summary {
    ($resource:expr, $family:ty, enable: $enable:expr, priority: $priority:expr) => {
        ProviderSummary {
            id: $resource.id.map(<$family as Family>::id_value),
            name: $resource.name.clone(),
            implementation: $resource.implementation.clone(),
            enable: $enable,
            priority: $priority,
            tags: $resource.tags.clone(),
        }
    };
}

impl From<AnyProvider> for ProviderSummary {
    fn from(provider: AnyProvider) -> Self {
        match &provider {
            AnyProvider::Indexer(r) => {
                summary!(r, Indexer, enable: r.enable, priority: r.priority)
            }
            AnyProvider::IndexerProxy(r) => {
                summary!(r, IndexerProxy, enable: None, priority: None)
            }
            AnyProvider::Application(r) => {
                summary!(r, Application, enable: r.enable, priority: None)
            }
            AnyProvider::DownloadClient(r) => {
                summary!(r, DownloadClient, enable: r.enable, priority: r.priority)
            }
            AnyProvider::Notification(r) => {
                summary!(r, Notification, enable: None, priority: None)
            }
        }
    }
}

impl AnyProvider {
    /// Decodes `body` as the model of `kind`.
    fn decode(kind: ProviderKind, body: serde_json::Value) -> Result<Self, Failure> {
        by_kind!(kind, K => Ok(decode_body::<K>(body, "body", K::MODEL)?.into()))
    }
}

impl AnyBulk {
    /// Decodes `body` as the bulk model of `kind`.
    fn decode(kind: BulkProviderKind, body: serde_json::Value) -> Result<Self, Failure> {
        Ok(match kind {
            BulkProviderKind::Indexer => {
                Self::Indexer(decode_body(body, "body", Indexer::BULK_MODEL)?)
            }
            BulkProviderKind::Application => {
                Self::Application(decode_body(body, "body", Application::BULK_MODEL)?)
            }
            BulkProviderKind::DownloadClient => {
                Self::DownloadClient(decode_body(body, "body", DownloadClient::BULK_MODEL)?)
            }
        })
    }
}

/// Parameters naming one provider kind.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KindParams {
    /// Provider kind.
    pub kind: ProviderKind,
}

/// Parameters for listing the providers of one kind.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Return full provider resources instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

/// Parameters targeting one persisted provider.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KindIdParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Positive identifier of the persisted provider.
    pub id: ProviderId,
}

/// Parameters for listing or selecting the provider schemas of one kind.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SchemaParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Any part of the template's name, definition name or implementation name, ignoring case.
    pub name: Option<String>,
    /// Exact implementation name to select, or all implementations when omitted.
    pub implementation: Option<String>,
    /// Optional positive one-based page number.
    pub page: Option<Page>,
    /// Number of templates per page, from 1 through 100.
    #[serde(default = "default_schema_page_size")]
    pub page_size: PageSize<MAX_SCHEMA_PAGE_SIZE>,
    /// Return full schema resources instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

/// Most templates one `prowlarr_get_provider_schema` page returns, so a page
/// of summaries fits the MCP response budget.
const MAX_SCHEMA_PAGE_SIZE: i32 = 100;

const fn default_schema_page_size() -> PageSize<MAX_SCHEMA_PAGE_SIZE> {
    PageSize::new_const::<25>()
}

/// Parameters for creating a provider.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Complete provider request body.
    pub body: serde_json::Value,
    /// Save despite validation warnings; an invalid setting or, when enabled,
    /// a failed connection test still refuses the save.
    #[serde(default)]
    pub force_save: bool,
}

/// Parameters for updating a provider.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Positive identifier of the persisted provider.
    pub id: ProviderId,
    /// Complete provider request body.
    pub body: serde_json::Value,
    /// Save despite validation warnings and without a connection test; an
    /// invalid setting still refuses the save.
    #[serde(default)]
    pub force_save: bool,
}

/// Parameters for testing provider settings without saving them.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TestParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Complete provider request body.
    pub body: serde_json::Value,
    /// Ask Prowlarr to run the test despite validation warnings.
    #[serde(default)]
    pub force_test: bool,
}

/// Parameters for invoking a named provider action.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ActionParams {
    /// Provider kind.
    pub kind: ProviderKind,
    /// Exact upstream provider action name.
    pub name: String,
    /// Complete provider action request body.
    pub body: serde_json::Value,
}

/// Parameters for updating providers of a bulk-capable kind.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BulkEditParams {
    /// Bulk-capable provider kind.
    pub kind: BulkProviderKind,
    /// Complete bulk request body.
    pub body: serde_json::Value,
    /// Return full provider resources instead of compact summaries.
    #[serde(default)]
    pub verbose: bool,
}

/// Parameters carrying one complete bulk body of a bulk-capable kind.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BulkParams {
    /// Bulk-capable provider kind.
    pub kind: BulkProviderKind,
    /// Complete bulk request body.
    pub body: serde_json::Value,
}

const fn force_save(force: bool) -> ForceSave {
    if force { ForceSave::Yes } else { ForceSave::No }
}

const fn force_test(force: bool) -> ForceTest {
    if force { ForceTest::Yes } else { ForceTest::No }
}

impl McpOperation for ListProviders {
    type Args = ListParams;
    type Shape = bool;
    type Result = Items<ProviderView>;
    fn params(params: ListParams) -> Result<(ProviderKind, bool), Failure> {
        Ok((params.kind, params.verbose))
    }
    fn result(output: Vec<AnyProvider>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

impl McpOperation for GetProvider {
    type Args = KindIdParams;
    type Shape = ();
    type Result = AnyProvider;
    fn params(params: KindIdParams) -> Result<((ProviderKind, ProviderId), ()), Failure> {
        Ok(((params.kind, params.id), ()))
    }
    fn result(output: AnyProvider, (): ()) -> AnyProvider {
        output
    }
}

impl McpOperation for GetProviderSchema {
    type Args = SchemaParams;
    type Shape = bool;
    type Result = Items<ProviderView>;
    fn params(params: SchemaParams) -> Result<(Self::Params, bool), Failure> {
        let mut filter = SchemaFilter::default();
        filter.name = params.name;
        filter.implementation = params.implementation;
        let page = params.page.unwrap_or(Page::new_const::<1>());
        let query = (params.kind, filter, page, params.page_size.uncapped());
        Ok((query, params.verbose))
    }
    fn result(output: RecordPage<AnyProvider>, verbose: bool) -> Self::Result {
        Items::project_page(output, verbose)
    }
}

impl McpOperation for CreateProvider {
    type Args = CreateParams;
    type Shape = ();
    type Result = AnyProvider;
    fn params(params: CreateParams) -> Result<((AnyProvider, ForceSave), ()), Failure> {
        let body = AnyProvider::decode(params.kind, params.body)?;
        Ok(((body, force_save(params.force_save)), ()))
    }
    fn result(output: AnyProvider, (): ()) -> AnyProvider {
        output
    }
}

impl McpOperation for UpdateProvider {
    type Args = UpdateParams;
    type Shape = ();
    type Result = AnyProvider;
    fn params(params: UpdateParams) -> Result<((ProviderId, AnyProvider, ForceSave), ()), Failure> {
        let body = AnyProvider::decode(params.kind, params.body)?;
        Ok(((params.id, body, force_save(params.force_save)), ()))
    }
    fn result(output: AnyProvider, (): ()) -> AnyProvider {
        output
    }
}

impl McpOperation for DeleteProvider {
    type Args = KindIdParams;
    type Shape = ();
    type Result = Receipt;
    fn params(params: KindIdParams) -> Result<((ProviderKind, ProviderId), ()), Failure> {
        Ok(((params.kind, params.id), ()))
    }
    fn result(output: Receipt, (): ()) -> Receipt {
        output
    }
}

impl McpOperation for TestProvider {
    type Args = TestParams;
    type Shape = ();
    type Result = ProviderTestResult;
    fn params(params: TestParams) -> Result<((AnyProvider, ForceTest), ()), Failure> {
        let body = AnyProvider::decode(params.kind, params.body)?;
        Ok(((body, force_test(params.force_test)), ()))
    }
    fn result(output: ProviderTestResult, (): ()) -> ProviderTestResult {
        output
    }
}

impl McpOperation for TestAllProviders {
    type Args = KindParams;
    type Shape = ();
    type Result = Items<ProviderTestAllResult<ProviderId>>;
    fn params(params: KindParams) -> Result<(ProviderKind, ()), Failure> {
        Ok((params.kind, ()))
    }
    fn result(output: Vec<ProviderTestAllResult<ProviderId>>, (): ()) -> Self::Result {
        output.into()
    }
}

impl McpOperation for RunProviderAction {
    type Args = ActionParams;
    type Shape = ();
    type Result = OpaqueResult;
    fn params(params: ActionParams) -> Result<((String, AnyProvider), ()), Failure> {
        let body = AnyProvider::decode(params.kind, params.body)?;
        Ok(((params.name, body), ()))
    }
    fn result(result: serde_json::Value, (): ()) -> OpaqueResult {
        OpaqueResult { result }
    }
}

impl McpOperation for BulkEditProviders {
    type Args = BulkEditParams;
    type Shape = bool;
    type Result = Items<ProviderView>;
    fn params(params: BulkEditParams) -> Result<(AnyBulk, bool), Failure> {
        Ok((AnyBulk::decode(params.kind, params.body)?, params.verbose))
    }
    fn result(output: Vec<AnyProvider>, verbose: bool) -> Self::Result {
        Items::project(output, verbose)
    }
}

impl McpOperation for BulkDeleteProviders {
    type Args = BulkParams;
    type Shape = ();
    type Result = Receipt;
    fn params(params: BulkParams) -> Result<(AnyBulk, ()), Failure> {
        Ok((AnyBulk::decode(params.kind, params.body)?, ()))
    }
    fn result(output: Receipt, (): ()) -> Receipt {
        output
    }
}
