//! Fetches the inputs of an indexer triage and fills in recent history.

use futures_util::{TryStreamExt, stream};

use super::{IndexerTriage, IndexerTriageQuery, evaluate, history_target};
use crate::client::history::HistoryRecords;
use crate::client::indexers::IndexerStatisticsQuery;
use crate::client::providers::Indexers;
use crate::client::system::System;
use crate::models::HistoryLimit;
use crate::{Error, Result};

const HISTORY_CONCURRENCY: usize = 4;

/// Runs the triage workflow on behalf of [`Indexers::triage`].
pub(crate) async fn run(
    indexers: Indexers<'_>,
    system: System<'_>,
    history: HistoryRecords<'_>,
    query: IndexerTriageQuery,
) -> Result<IndexerTriage> {
    let window = query.window()?;
    let history_limit = HistoryLimit::from(query.history_limit);
    let statistics_query = IndexerStatisticsQuery::default()
        .start_date(window.start)
        .end_date(window.end);
    let (configured, statuses, checks, statistics) = tokio::try_join!(
        indexers.list(),
        indexers.status(),
        system.health(),
        indexers.statistics(statistics_query),
    )?;
    let statistics = statistics.indexers.unwrap_or_default();

    let mut report = evaluate(window, &configured, &statuses, &statistics, checks);

    stream::iter(
        report
            .indexers
            .iter_mut()
            .filter_map(|entry| history_target(entry).map(|id| Ok::<_, Error>((entry, id)))),
    )
    .try_for_each_concurrent(HISTORY_CONCURRENCY, |(entry, id)| async move {
        entry.recent_history = history.for_indexer(id, history_limit, None).await?;
        Ok(())
    })
    .await?;

    Ok(report)
}
