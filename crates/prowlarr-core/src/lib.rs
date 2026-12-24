//! [`ProwlarrClient`]: crate::ProwlarrClient
//! [`BaseUrl`]: crate::BaseUrl
//! [`Error::outcome_unknown`]: crate::Error::outcome_unknown
//! [`base_url`]: crate::base_url
//! [`client`]: crate::client
//! [`error`]: crate::error
//! [`models`]: crate::models
//! [`models::SearchType`]: crate::models::SearchType
//! [`models::SearchLimit`]: crate::models::SearchLimit
//! [`models::Offset`]: crate::models::Offset
//! [`models::Page`]: crate::models::Page
//! [`models::PageSize`]: crate::models::PageSize
//! [`models::HistoryEventFilter`]: crate::models::HistoryEventFilter
//! [`models::HistoryLimit`]: crate::models::HistoryLimit
//! [`models::TriageHistoryLimit`]: crate::models::TriageHistoryLimit
//! [`prelude`]: crate::prelude
//! [`redact`]: crate::redact
#![cfg_attr(feature = "config", doc = "[`config`]: crate::config")]
#![cfg_attr(feature = "config", doc = "[`env`]: crate::env")]
#![cfg_attr(feature = "test-util", doc = "[`testing`]: crate::testing")]
#![doc = include_str!("../README.md")]

/// Validates the Prowlarr base URL every request is built from.
pub mod base_url;
/// Groups the high-level [`ProwlarrClient`] workflows and input types.
pub mod client;
/// Loads client configuration from files and environment variables.
#[cfg(feature = "config")]
pub mod config;
/// Abstracts environment-variable access for deterministic configuration loading.
#[cfg(feature = "config")]
pub mod env;
/// Defines failures shared by low-level endpoints and high-level workflows.
pub mod error;
/// Defines Prowlarr request, response, and identifier types.
pub mod models;
/// Re-exports the types most programs that use the client need.
pub mod prelude;
/// Masks credentials in text bound for a log or a diagnostic.
pub mod redact;
/// Answers requests from memory, for tests of code built on the client.
#[cfg(feature = "test-util")]
pub mod testing;

pub use base_url::BaseUrl;
pub use client::{
    ApplicationSyncCheckOptions, ApplicationSyncRequest, CommandWaitOptions, ForceSave, ForceTest,
    HistoryQuery, IndexerStatisticsQuery, IndexerTriage, IndexerTriageEntry, IndexerTriageQuery,
    IndexerVerdict, LogFileName, LogLevel, LogQuery, ProviderActionResult, ProviderTestAllResult,
    ProviderTestResult, ProviderValidationFailure, ProwlarrClient, ProwlarrClientBuilder, Request,
    SchemaFilter, SearchQuery,
};
#[cfg(feature = "config")]
pub use config::{Config, ConfigOverrides};
pub use error::{Error, Result};
pub use reqwest::Method;
pub use secrecy::{ExposeSecret, SecretString};
