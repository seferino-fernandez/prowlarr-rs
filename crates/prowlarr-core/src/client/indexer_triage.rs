//! Joins indexer status, health, windowed statistics, and recent history into
//! one verdict per configured indexer.
//!
//! [`Indexers::triage`](super::Indexers::triage) runs the workflow. Use
//! [`IndexerTriageQuery`] to set the evaluation time, the statistics window,
//! and the history bound. The workflow only reads; it never tests indexers.

mod evaluate;
mod run;
mod types;

pub(crate) use evaluate::{evaluate, history_target};
pub(crate) use run::run;
pub(crate) use types::Window;
pub use types::{IndexerTriage, IndexerTriageEntry, IndexerTriageQuery, IndexerVerdict};

#[cfg(test)]
mod tests;
