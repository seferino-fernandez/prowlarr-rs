//! The one walk over every curated operation.

use crate::Operation;

/// Receives every operation of the catalogue, in [`visit`] order.
///
/// [`Visitor::operation`] sees every operation; `Visitor::cli` and
/// `Visitor::mcp`, with the `cli` and `mcp` features, see those the matching
/// adapter exposes.
pub trait Visitor {
    /// Called for every operation.
    fn operation<O: Operation>(&mut self) {}

    /// Called for every operation the CLI exposes.
    #[cfg(feature = "cli")]
    fn cli<O: crate::cli::CliOperation>(&mut self) {}

    /// Called for every operation the MCP server exposes.
    #[cfg(feature = "mcp")]
    fn mcp<O: crate::mcp::McpOperation>(&mut self) {}
}

#[cfg(feature = "cli")]
trait CliEntry: crate::cli::CliOperation {}
#[cfg(feature = "cli")]
impl<T: crate::cli::CliOperation> CliEntry for T {}
#[cfg(not(feature = "cli"))]
trait CliEntry {}
#[cfg(not(feature = "cli"))]
impl<T> CliEntry for T {}

#[cfg(feature = "mcp")]
trait McpEntry: crate::mcp::McpOperation {}
#[cfg(feature = "mcp")]
impl<T: crate::mcp::McpOperation> McpEntry for T {}
#[cfg(not(feature = "mcp"))]
trait McpEntry {}
#[cfg(not(feature = "mcp"))]
impl<T> McpEntry for T {}

/// Registers an operation with both adapter faces; each adapter sees it only
/// when its face is exposed.
fn both<O: Operation + CliEntry + McpEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    cli_face::<O>(visitor);
    mcp_face::<O>(visitor);
}

/// Registers an operation without an MCP face.
fn cli_only<O: Operation + CliEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    cli_face::<O>(visitor);
}

/// Registers an operation without a CLI face.
fn mcp_only<O: Operation + McpEntry>(visitor: &mut impl Visitor) {
    visitor.operation::<O>();
    mcp_face::<O>(visitor);
}

#[cfg_attr(
    not(feature = "cli"),
    expect(unused_variables, reason = "no CLI face to visit")
)]
fn cli_face<O: Operation + CliEntry>(visitor: &mut impl Visitor) {
    #[cfg(feature = "cli")]
    if O::SPEC.cli.face().is_some() {
        visitor.cli::<O>();
    }
}

#[cfg_attr(
    not(feature = "mcp"),
    expect(unused_variables, reason = "no MCP face to visit")
)]
fn mcp_face<O: Operation + McpEntry>(visitor: &mut impl Visitor) {
    #[cfg(feature = "mcp")]
    if O::SPEC.mcp.face().is_some() {
        visitor.mcp::<O>();
    }
}

/// Registers the kind-keyed provider tools.
fn kind_keyed(visitor: &mut impl Visitor) {
    use crate::ops::providers::{
        BulkDeleteProviders, BulkEditProviders, CreateProvider, DeleteProvider, GetProvider,
        GetProviderSchema, ListProviders, RunProviderAction, TestAllProviders, TestProvider,
        UpdateProvider,
    };
    mcp_only::<ListProviders>(visitor);
    mcp_only::<GetProvider>(visitor);
    mcp_only::<GetProviderSchema>(visitor);
    mcp_only::<CreateProvider>(visitor);
    mcp_only::<UpdateProvider>(visitor);
    mcp_only::<DeleteProvider>(visitor);
    mcp_only::<TestProvider>(visitor);
    mcp_only::<TestAllProviders>(visitor);
    mcp_only::<RunProviderAction>(visitor);
    mcp_only::<BulkEditProviders>(visitor);
    mcp_only::<BulkDeleteProviders>(visitor);
}

/// Registers the CLI operations of one provider family; the MCP server serves
/// them through the kind-keyed provider tools.
fn provider_family<K>(visitor: &mut impl Visitor)
where
    K: crate::ops::providers::Family,
    crate::ops::providers::List<K>: CliEntry,
    crate::ops::providers::Get<K>: CliEntry,
    crate::ops::providers::Create<K>: CliEntry,
    crate::ops::providers::Update<K>: CliEntry,
    crate::ops::providers::Delete<K>: CliEntry,
    crate::ops::providers::Schema<K>: CliEntry,
    crate::ops::providers::Test<K>: CliEntry,
    crate::ops::providers::TestAll<K>: CliEntry,
    crate::ops::providers::Action<K>: CliEntry,
{
    use crate::ops::providers::{Action, Create, Delete, Get, List, Schema, Test, TestAll, Update};
    cli_only::<List<K>>(visitor);
    cli_only::<Get<K>>(visitor);
    cli_only::<Create<K>>(visitor);
    cli_only::<Update<K>>(visitor);
    cli_only::<Delete<K>>(visitor);
    cli_only::<Schema<K>>(visitor);
    cli_only::<Test<K>>(visitor);
    cli_only::<TestAll<K>>(visitor);
    cli_only::<Action<K>>(visitor);
}

/// Registers the bulk CLI operations of one provider family.
fn bulk_family<K>(visitor: &mut impl Visitor)
where
    K: crate::ops::providers::BulkFamily,
    crate::ops::providers::BulkUpdate<K>: CliEntry,
    crate::ops::providers::BulkDelete<K>: CliEntry,
{
    cli_only::<crate::ops::providers::BulkUpdate<K>>(visitor);
    cli_only::<crate::ops::providers::BulkDelete<K>>(visitor);
}

/// Walks the whole catalogue: the one list of curated operations.
///
/// Operations arrive group by group in [`GROUPS`](crate::GROUPS) order, and within a group
/// in the order the CLI adds them to its command tree.
pub fn visit(visitor: &mut impl Visitor) {
    use crate::ops::{app_profiles, applications, commands, history, indexers, logs};
    use crate::ops::{releases, system, tags};
    use prowlarr_core::models::{Application, DownloadClient, Indexer, IndexerProxy, Notification};

    both::<system::Status>(visitor);
    both::<system::Ping>(visitor);
    both::<system::Restart>(visitor);
    both::<system::Shutdown>(visitor);
    both::<system::Health>(visitor);
    both::<system::Tasks>(visitor);
    both::<system::Task>(visitor);
    both::<system::Backups>(visitor);
    both::<system::Updates>(visitor);
    both::<system::HostConfig>(visitor);

    both::<releases::Search>(visitor);
    both::<releases::Grab>(visitor);
    both::<releases::GrabBulk>(visitor);

    provider_family::<Indexer>(visitor);
    bulk_family::<Indexer>(visitor);
    both::<indexers::Status>(visitor);
    both::<indexers::Stats>(visitor);
    both::<indexers::Triage>(visitor);
    both::<indexers::Categories>(visitor);

    provider_family::<IndexerProxy>(visitor);

    provider_family::<Application>(visitor);
    bulk_family::<Application>(visitor);
    both::<applications::SyncCheck>(visitor);

    both::<app_profiles::List>(visitor);
    both::<app_profiles::Get>(visitor);
    both::<app_profiles::Create>(visitor);
    both::<app_profiles::Update>(visitor);
    both::<app_profiles::Delete>(visitor);
    both::<app_profiles::Schema>(visitor);

    provider_family::<DownloadClient>(visitor);
    bulk_family::<DownloadClient>(visitor);

    provider_family::<Notification>(visitor);

    kind_keyed(visitor);

    both::<tags::List>(visitor);
    both::<tags::Get>(visitor);
    both::<tags::ListDetails>(visitor);
    both::<tags::GetDetails>(visitor);

    both::<commands::Run>(visitor);
    both::<commands::Get>(visitor);

    both::<history::List>(visitor);
    cli_only::<history::Since>(visitor);
    mcp_only::<history::SincePage>(visitor);
    both::<history::Indexer>(visitor);

    both::<logs::List>(visitor);
    both::<logs::Files>(visitor);
    both::<logs::File>(visitor);
}
