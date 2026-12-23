//! Reports which enabled indexers each application is eligible to receive.
//!
//! [`Applications::sync_check`](super::Applications::sync_check) builds an
//! [`ApplicationSyncCheck`] from the configured applications, indexers, tags,
//! and a test of every application.
//!
//! # Tag eligibility
//!
//! An application takes part in indexer sync only when its sync level is
//! `addOnly` or `fullSync`. An application with sync level `disabled`, or an
//! unrecognized level, is eligible for no indexers. An application without
//! tags is eligible for every enabled indexer. An application with tags is
//! eligible for the enabled indexers that share at least one tag with it.
//! Disabled indexers are never eligible.
//!
//! Prowlarr also skips indexers whose settings fail validation and
//! applications in failure backoff. The report does not model either, so an
//! eligible indexer can still be skipped by a real sync.

mod build;
mod types;

pub(crate) use build::build;
pub use types::{
    ApplicationSyncCheck, ApplicationSyncCheckOptions, ApplicationSyncEntry,
    ApplicationSyncRequest, IndexerSummary, TagSummary,
};

#[cfg(test)]
mod tests;
