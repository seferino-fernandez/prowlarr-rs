//! Query, verdict and report types for an indexer triage.

use std::fmt;

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::models::{Health, History, IndexerId, TriageHistoryLimit};
use crate::{Error, Result};

/// Builds the evaluation time, statistics window, and history bound for an
/// indexer triage.
///
/// The window ends at `end_date`, or at `now` when unset, and starts at
/// `start_date`, or 24 hours before the window end when unset. The caller
/// supplies `now`, normally the current time, so the workflow never reads a
/// clock.
///
/// # Examples
///
/// ```
/// use jiff::Timestamp;
/// use prowlarr_core::IndexerTriageQuery;
/// use prowlarr_core::models::TriageHistoryLimit;
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let now: Timestamp = "2026-07-17T12:00:00Z".parse()?;
/// let query = IndexerTriageQuery::new(now).history_limit(TriageHistoryLimit::new(5)?);
///
/// assert_eq!(query.now, now);
/// assert_eq!(query.start_date, None);
/// assert_eq!(query.end_date, None);
/// assert_eq!(query.history_limit.get(), 5);
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct IndexerTriageQuery {
    /// Moment the verdicts are evaluated at; backoff counts only when it ends later.
    pub now: Timestamp,
    /// Optional inclusive UTC window start.
    pub start_date: Option<Timestamp>,
    /// Optional inclusive UTC window end.
    pub end_date: Option<Timestamp>,
    /// Positive maximum number of history records read per non-healthy indexer.
    pub history_limit: TriageHistoryLimit,
}

impl IndexerTriageQuery {
    /// Number of history records read per non-healthy indexer by default.
    pub const DEFAULT_HISTORY_LIMIT: TriageHistoryLimit = TriageHistoryLimit::new_const::<10>();

    /// Creates a query evaluated at `now` over the 24 hours before it.
    #[must_use]
    pub const fn new(now: Timestamp) -> Self {
        Self {
            now,
            start_date: None,
            end_date: None,
            history_limit: Self::DEFAULT_HISTORY_LIMIT,
        }
    }

    /// Sets the optional inclusive UTC window start.
    #[must_use]
    pub const fn start_date(mut self, value: Timestamp) -> Self {
        self.start_date = Some(value);
        self
    }

    /// Sets the optional inclusive UTC window end.
    #[must_use]
    pub const fn end_date(mut self, value: Timestamp) -> Self {
        self.end_date = Some(value);
        self
    }

    /// Sets the positive maximum number of history records per non-healthy indexer.
    #[must_use]
    pub const fn history_limit(mut self, value: TriageHistoryLimit) -> Self {
        self.history_limit = value;
        self
    }

    /// Resolves the evaluation time and the inclusive statistics window.
    pub(super) fn window(&self) -> Result<Window> {
        let end = self.end_date.unwrap_or(self.now);
        let start = match self.start_date {
            Some(start) => start,
            None => end
                .checked_sub(SignedDuration::from_hours(24))
                .map_err(|_below_range| Error::InvalidInput {
                    field: "end_date",
                    message: "is too early to start a 24-hour window".to_string(),
                })?,
        };
        if start > end {
            return Err(Error::InvalidInput {
                field: "start_date",
                message: "must not be later than end_date".to_string(),
            });
        }
        Ok(Window {
            now: self.now,
            start,
            end,
        })
    }
}

/// Classifies one configured indexer from its enabled flag, status, and
/// window statistics.
///
/// The rules apply in this order, and the first one that matches wins:
///
/// 1. [`Disabled`](Self::Disabled): the indexer is not enabled.
/// 2. [`Failing`](Self::Failing): its status has a disabled-until time later
///    than the evaluation time, meaning Prowlarr is backing off from it.
/// 3. [`Degraded`](Self::Degraded): the window has failed queries or failed
///    grabs, or the most recent failure falls inside the window.
/// 4. [`Healthy`](Self::Healthy): anything else.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IndexerVerdict {
    /// The indexer is not enabled.
    Disabled,
    /// Prowlarr is backing off from the indexer until a later time.
    Failing,
    /// The indexer recorded failures inside the window.
    Degraded,
    /// No rule above matched.
    Healthy,
}

impl fmt::Display for IndexerVerdict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Disabled => "disabled",
            Self::Failing => "failing",
            Self::Degraded => "degraded",
            Self::Healthy => "healthy",
        })
    }
}

/// Reports one configured indexer's verdict with the evidence behind it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerTriageEntry {
    /// Indexer identifier as reported by Prowlarr.
    pub id: Option<IndexerId>,
    /// Indexer display name.
    pub name: Option<String>,
    /// Whether Prowlarr reports the indexer as enabled; an absent flag counts as not enabled.
    pub enabled: bool,
    /// Verdict from the rule documented on [`IndexerVerdict`].
    pub verdict: IndexerVerdict,
    /// Short human-readable reasons for the verdict.
    pub reasons: Vec<String>,
    /// UTC time until which Prowlarr backs off from the indexer.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::models::TimestampSchema>")
    )]
    pub disabled_till: Option<Timestamp>,
    /// UTC time of the indexer's most recent failure.
    #[cfg_attr(
        feature = "schema",
        schemars(with = "Option<crate::models::TimestampSchema>")
    )]
    pub most_recent_failure: Option<Timestamp>,
    /// Queries in the window; absent when Prowlarr reported no statistics row.
    pub queries: Option<i32>,
    /// Failed queries in the window; absent when Prowlarr reported no statistics row.
    pub failed_queries: Option<i32>,
    /// Grabs in the window; absent when Prowlarr reported no statistics row.
    pub grabs: Option<i32>,
    /// Failed grabs in the window; absent when Prowlarr reported no statistics row.
    pub failed_grabs: Option<i32>,
    /// Average query response time in milliseconds over the window.
    pub average_response_time: Option<i32>,
    /// Most recent history records, read only for non-healthy indexers.
    pub recent_history: Vec<History>,
}

/// Reports one verdict per configured indexer and the indexer-related health checks.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexerTriage {
    /// UTC time the verdicts were evaluated at.
    #[cfg_attr(feature = "schema", schemars(with = "crate::models::TimestampSchema"))]
    pub evaluated_at: Timestamp,
    /// Inclusive UTC start of the statistics window.
    #[cfg_attr(feature = "schema", schemars(with = "crate::models::TimestampSchema"))]
    pub window_start: Timestamp,
    /// Inclusive UTC end of the statistics window.
    #[cfg_attr(feature = "schema", schemars(with = "crate::models::TimestampSchema"))]
    pub window_end: Timestamp,
    /// One entry per configured indexer, ordered by name.
    pub indexers: Vec<IndexerTriageEntry>,
    /// Indexer-related health checks; Prowlarr does not say which indexer each one concerns.
    pub health_checks: Vec<Health>,
}

/// Evaluation time and inclusive statistics window of one triage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Window {
    /// Moment the verdicts are evaluated at.
    pub(crate) now: Timestamp,
    /// Inclusive UTC window start.
    pub(crate) start: Timestamp,
    /// Inclusive UTC window end.
    pub(crate) end: Timestamp,
}
