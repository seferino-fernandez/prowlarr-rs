//! Provider operations, generic over the provider family.
//!
//! Nine operations are shared by every family and two bulk operations by
//! bulk-capable families; the kind-keyed operations serve every family as one
//! MCP tool per verb.

mod family;
mod kind_keyed;
mod kinds;
mod macros;
mod operations;

#[cfg(feature = "cli")]
mod cli_args;
#[cfg(feature = "mcp")]
mod mcp_args;

pub use family::{BulkFamily, Family, FamilyOperationText, OperationText};
#[cfg(feature = "mcp")]
use kind_keyed::kinds_text;
pub use kind_keyed::{
    AnyBulk, AnyProvider, BulkDeleteProviders, BulkEditProviders, BulkProviderKind, CreateProvider,
    DeleteProvider, GetProvider, GetProviderSchema, ListProviders, ProviderId, ProviderKind,
    RunProviderAction, TestAllProviders, TestProvider, UpdateProvider,
};
pub use operations::{
    Action, BulkDelete, BulkUpdate, Create, Delete, Get, List, Schema, Test, TestAll, Update,
};
