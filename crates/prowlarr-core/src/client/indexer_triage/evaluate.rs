//! Classifies each configured indexer from already-fetched values.

use jiff::Timestamp;

use super::{IndexerTriage, IndexerTriageEntry, IndexerVerdict, Window};
use crate::models::{Health, Indexer, IndexerId, IndexerStatistics, IndexerStatus, Reference};

/// Reports whether a health check comes from an indexer-related source.
fn is_indexer_health_check(check: &Health) -> bool {
    check
        .source
        .as_deref()
        .is_some_and(|source| source.starts_with("Indexer") || source == "OutdatedDefinitionCheck")
}

/// `value` in RFC 3339 with its fraction truncated to whole seconds.
fn timestamp(value: Timestamp) -> String {
    format!("{value:.0}")
}

fn counted(count: i32, singular: &str, plural: &str) -> String {
    let noun = if count == 1 { singular } else { plural };
    format!("{count} {noun} in the window")
}

/// Builds the triage report from already-fetched values, evaluated at
/// `window.now`.
///
/// Entries are ordered by case-insensitive name, then by exact name, then by
/// id, keeping Prowlarr's order for full ties. Every entry's `recent_history`
/// is empty; [`history_target`] names the entries whose history the workflow
/// reads.
pub(crate) fn evaluate(
    window: Window,
    configured: &[Indexer],
    statuses: &[IndexerStatus],
    statistics: &[IndexerStatistics],
    health_checks: Vec<Health>,
) -> IndexerTriage {
    let mut ordered = configured.iter().collect::<Vec<_>>();
    ordered.sort_by_cached_key(|indexer| {
        let indexer: &Indexer = indexer;
        let name = indexer.name.as_deref().unwrap_or_default();
        (name.to_lowercase(), name, indexer.id)
    });
    IndexerTriage {
        evaluated_at: window.now,
        window_start: window.start,
        window_end: window.end,
        indexers: ordered
            .into_iter()
            .map(|indexer| entry(indexer, statuses, statistics, &window))
            .collect(),
        health_checks: health_checks
            .into_iter()
            .filter(is_indexer_health_check)
            .collect(),
    }
}

/// Names the indexer whose recent history belongs in `entry`: every
/// non-healthy entry that has an id.
pub(crate) fn history_target(entry: &IndexerTriageEntry) -> Option<IndexerId> {
    entry
        .id
        .filter(|_| entry.verdict != IndexerVerdict::Healthy)
}

fn entry(
    indexer: &Indexer,
    statuses: &[IndexerStatus],
    statistics: &[IndexerStatistics],
    window: &Window,
) -> IndexerTriageEntry {
    let id = indexer.id;
    let status = statuses
        .iter()
        .find(|status| id.is_some() && status.indexer_id.and_then(Reference::id) == id);
    let row = statistics
        .iter()
        .find(|row| id.is_some() && row.indexer_id.and_then(Reference::id) == id);
    let enabled = indexer.enable == Some(true);
    let disabled_till = status.and_then(|status| status.disabled_till);
    let most_recent_failure = status.and_then(|status| status.most_recent_failure);
    let failed_queries = row.and_then(|row| row.number_of_failed_queries);
    let failed_grabs = row.and_then(|row| row.number_of_failed_grabs);

    let (verdict, reasons) = if !enabled {
        (
            IndexerVerdict::Disabled,
            vec!["indexer is not enabled".to_string()],
        )
    } else if let Some(until) = disabled_till.filter(|until| *until > window.now) {
        (
            IndexerVerdict::Failing,
            vec![format!("in backoff until {}", timestamp(until))],
        )
    } else {
        let mut reasons = Vec::new();
        if let Some(count) = failed_queries.filter(|count| *count > 0) {
            reasons.push(counted(count, "failed query", "failed queries"));
        }
        if let Some(count) = failed_grabs.filter(|count| *count > 0) {
            reasons.push(counted(count, "failed grab", "failed grabs"));
        }
        if let Some(failure) =
            most_recent_failure.filter(|failure| (window.start..=window.end).contains(failure))
        {
            reasons.push(format!(
                "most recent failure at {} is inside the window",
                timestamp(failure)
            ));
        }
        if reasons.is_empty() {
            (
                IndexerVerdict::Healthy,
                vec!["no failures recorded in the window".to_string()],
            )
        } else {
            (IndexerVerdict::Degraded, reasons)
        }
    };

    IndexerTriageEntry {
        id,
        name: indexer.name.clone(),
        enabled,
        verdict,
        reasons,
        disabled_till,
        most_recent_failure,
        queries: row.and_then(|row| row.number_of_queries),
        failed_queries,
        grabs: row.and_then(|row| row.number_of_grabs),
        failed_grabs,
        average_response_time: row.and_then(|row| row.average_response_time),
        recent_history: Vec::new(),
    }
}
