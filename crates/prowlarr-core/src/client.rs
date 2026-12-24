//! Groups common Prowlarr operations into focused high-level workflows.
//!
//! Construct [`ProwlarrClient`] with [`ProwlarrClient::builder`], then select a
//! workflow with [`ProwlarrClient::system`], [`ProwlarrClient::search`],
//! [`ProwlarrClient::indexers`], [`ProwlarrClient::applications`],
//! [`ProwlarrClient::download_clients`], [`ProwlarrClient::notifications`],
//! [`ProwlarrClient::tags`], [`ProwlarrClient::history`],
//! [`ProwlarrClient::commands`], or [`ProwlarrClient::logs`]. The workflow
//! values borrow the client configuration and are inexpensive to create.
//!
//! The five provider resources, application profiles, and tags share one
//! generic [`Resources`](crate::client::Resources) handle;
//! [`ProwlarrClient::resources`] selects it for any
//! [`Resource`](crate::client::Resource), and [`ProwlarrClient::providers`]
//! for any [`ProviderResource`](crate::client::ProviderResource). Host, UI
//! and download-client settings share one
//! [`ConfigHandle`](crate::client::ConfigHandle), selected through
//! [`ProwlarrClient::settings`].

mod application_sync_check;
mod applications;
mod assertions;
mod background_commands;
mod builder;
mod command_wait;
mod history;
mod http_transport;
mod indexer_triage;
mod indexers;
mod logs;
mod providers;
mod prowlarr_client;
mod raw_request;
mod request;
mod resources;
mod route;
mod search;
mod settings;
mod system;
mod tags;
pub(crate) mod transport;
mod types;

pub use crate::models::LogFileName;
pub use crate::models::LogLevel;
pub use crate::models::{
    ProviderActionResult, ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure,
};
pub use application_sync_check::{
    ApplicationSyncCheck, ApplicationSyncCheckOptions, ApplicationSyncEntry,
    ApplicationSyncRequest, IndexerSummary, TagSummary,
};
pub use applications::AppProfiles;
pub use background_commands::{AllowedCommand, Commands};
pub use builder::ProwlarrClientBuilder;
#[cfg(feature = "config")]
pub(crate) use builder::{DEFAULT_TIMEOUT, DEFAULT_TRANSFER_TIMEOUT};
pub use command_wait::CommandWaitOptions;
pub use history::{HistoryQuery, HistoryRecords};
pub use indexer_triage::{IndexerTriage, IndexerTriageEntry, IndexerTriageQuery, IndexerVerdict};
pub use indexers::IndexerStatisticsQuery;
pub use logs::{LogQuery, Logs};
pub use providers::{
    Applications, BulkProvider, DownloadClients, IndexerProxies, Indexers, Notifications,
    ProviderResource, SchemaFilter,
};
pub use prowlarr_client::ProwlarrClient;
pub use raw_request::Request;
pub use resources::{Resource, Resources, SaveOptions};
pub use search::{Search, SearchQuery};
pub use settings::{
    ConfigHandle, ConfigSingleton, DownloadClientSettings, HostSettings, Settings, UiSettings,
};
pub use system::System;
pub use tags::Tags;
pub use types::{ForceSave, ForceTest};
