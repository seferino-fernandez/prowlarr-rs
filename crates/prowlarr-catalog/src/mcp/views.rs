//! Compact views list tools return unless asked for full records.
//!
//! Each summary keeps the fields a user decides on, under the same keys as
//! the full model, so a caller can switch to `verbose: true` without
//! relearning the shape.

use jiff::Timestamp;
use prowlarr_core::models::{
    Backup, BackupId, BackupType, Health, HealthCheckResult, History, HistoryEventType, HistoryId,
    IndexerId, IndexerStatus, Log, Reference, Tag, TagId, Task, TaskId, TimestampSchema, Update,
};
use schemars::JsonSchema;
use serde::Serialize;

use super::macros::summary;

/// A record as its summary, or whole.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Projection<S, F> {
    /// The compact view.
    Summary(S),
    /// The full record.
    Full(F),
}

summary! {
    /// One history record: what happened, when, on which indexer, and
    /// whether it worked.
    HistorySummary from History {
        /// Persisted history record identifier.
        id: HistoryId,
        /// UTC time of the event.
        #[schemars(with = "Option<TimestampSchema>")]
        date: Timestamp,
        /// Kind of event.
        event_type: HistoryEventType,
        /// Indexer the event concerns.
        indexer_id: Reference<IndexerId>,
        /// Whether the event succeeded.
        successful: bool,
    }
}

summary! {
    /// One log entry without its exception detail.
    LogSummary from Log {
        /// UTC time of the entry.
        #[schemars(with = "Option<TimestampSchema>")]
        time: Timestamp,
        /// Severity.
        level: String,
        /// Component that logged the entry.
        logger: String,
        /// Logged message.
        message: String,
    }
}

summary! {
    /// One scheduled task and when it runs.
    TaskSummary from Task {
        /// Persisted task identifier.
        id: TaskId,
        /// Display name.
        name: String,
        /// Minutes between runs.
        interval: i32,
        /// UTC time the task last ran.
        #[schemars(with = "Option<TimestampSchema>")]
        last_execution: Timestamp,
        /// UTC time the task runs next.
        #[schemars(with = "Option<TimestampSchema>")]
        next_execution: Timestamp,
    }
}

summary! {
    /// One backup archive without its filesystem path.
    BackupSummary from Backup {
        /// Persisted backup identifier.
        id: BackupId,
        /// Archive file name.
        name: String,
        /// What created the archive.
        r#type: BackupType,
        /// Archive size in bytes.
        size: i64,
        /// UTC time the archive was written.
        #[schemars(with = "Option<TimestampSchema>")]
        time: Timestamp,
    }
}

summary! {
    /// One installed or available update.
    UpdateSummary from Update {
        /// Version number.
        version: String,
        /// Release branch.
        branch: String,
        /// UTC release time.
        #[schemars(with = "Option<TimestampSchema>")]
        release_date: Timestamp,
        /// Whether this version is installed.
        installed: bool,
        /// Whether this version can be installed.
        installable: bool,
        /// Whether this is the latest version.
        latest: bool,
    }
}

summary! {
    /// One health check result without its documentation link.
    HealthSummary from Health {
        /// Component that produced the result.
        source: String,
        /// Severity.
        r#type: HealthCheckResult,
        /// What is wrong.
        message: String,
    }
}

summary! {
    /// One indexer's failure and back-off state.
    IndexerStatusSummary from IndexerStatus {
        /// Indexer the status belongs to.
        indexer_id: Reference<IndexerId>,
        /// UTC time until which Prowlarr backs off from the indexer.
        #[schemars(with = "Option<TimestampSchema>")]
        disabled_till: Timestamp,
        /// UTC time of the most recent failure.
        #[schemars(with = "Option<TimestampSchema>")]
        most_recent_failure: Timestamp,
    }
}

summary! {
    /// One tag without properties this client does not model.
    TagSummary from Tag {
        /// Persisted tag identifier.
        id: TagId,
        /// Tag label.
        label: String,
    }
}
