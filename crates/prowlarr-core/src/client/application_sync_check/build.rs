//! Builds the sync-check report from the data the workflow read.

use std::collections::BTreeMap;

use super::{ApplicationSyncCheck, ApplicationSyncEntry, IndexerSummary, TagSummary};
use crate::models::{
    Application, ApplicationId, ApplicationSyncLevel, Indexer, ProviderTestAllResult,
    ProviderTestResult, TagDetails, TagId,
};

/// An enabled indexer with the tags tag eligibility compares.
struct EnabledIndexer {
    summary: IndexerSummary,
    tags: Vec<TagId>,
}

/// Builds the report without a sync from the data the workflow read.
///
/// Applies tag eligibility, finds the enabled indexers no application is
/// eligible for, and joins each application with its test-all result. An
/// application, or an enabled indexer, without an id is an
/// [`InvalidInput`](crate::Error::InvalidInput) error.
pub(crate) fn build(
    applications: Vec<Application>,
    indexers: Vec<Indexer>,
    tags: Vec<TagDetails>,
    results: Vec<ProviderTestAllResult<ApplicationId>>,
) -> crate::Result<ApplicationSyncCheck> {
    let mut tests = results
        .into_iter()
        .map(|result| (result.id, test_result(result)))
        .collect::<BTreeMap<_, _>>();
    let labels = tags
        .into_iter()
        .filter_map(|tag| Some((tag.id?, tag.label)))
        .collect::<BTreeMap<_, _>>();
    let enabled = indexers
        .into_iter()
        .filter(|indexer| indexer.enable == Some(true))
        .map(|indexer| {
            Ok(EnabledIndexer {
                summary: IndexerSummary {
                    id: indexer.id.ok_or_else(|| crate::Error::InvalidInput {
                        field: "indexer_id",
                        message: "must be positive for an existing resource".to_string(),
                    })?,
                    name: indexer.name,
                },
                tags: indexer.tags.unwrap_or_default(),
            })
        })
        .collect::<crate::Result<Vec<_>>>()?;

    let mut received_by_any = vec![false; enabled.len()];
    let mut entries = Vec::with_capacity(applications.len());
    for application in applications {
        let id = application.id.ok_or_else(|| crate::Error::InvalidInput {
            field: "application_id",
            message: "must be positive for an existing resource".to_string(),
        })?;
        let application_tags = application.tags.unwrap_or_default();
        let takes_part = matches!(
            application.sync_level,
            Some(ApplicationSyncLevel::AddOnly | ApplicationSyncLevel::FullSync)
        );
        let mut eligible_indexers = Vec::new();
        for (indexer, received) in enabled.iter().zip(&mut received_by_any) {
            let shares_tag = application_tags.is_empty()
                || application_tags
                    .iter()
                    .any(|tag| indexer.tags.contains(tag));
            if takes_part && shares_tag {
                *received = true;
                eligible_indexers.push(indexer.summary.clone());
            }
        }
        let tag_summaries = application_tags
            .into_iter()
            .map(|tag| TagSummary {
                id: tag,
                label: labels.get(&tag).cloned().flatten(),
            })
            .collect();
        entries.push(ApplicationSyncEntry {
            id,
            name: application.name,
            implementation: application.implementation,
            sync_level: application.sync_level,
            tags: tag_summaries,
            test: tests.remove(&id),
            eligible_indexers,
        });
    }

    let unsynced_indexers = enabled
        .into_iter()
        .zip(received_by_any)
        .filter(|(_, received)| !received)
        .map(|(indexer, _)| indexer.summary)
        .collect();
    Ok(ApplicationSyncCheck {
        applications: entries,
        unsynced_indexers,
        sync: None,
    })
}

/// Keeps a test-all result without its id.
fn test_result(result: ProviderTestAllResult<ApplicationId>) -> ProviderTestResult {
    ProviderTestResult {
        is_valid: result.is_valid,
        failures: result.failures,
    }
}
