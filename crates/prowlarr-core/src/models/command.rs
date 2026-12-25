//! Commands queued for execution by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Describes a queued command and its execution state.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct Command {
    /// Persisted command identifier.
    #[serde(default, deserialize_with = "super::id::deserialize_optional_id")]
    pub id: Option<models::CommandId>,
    /// Stable command name, such as `ApplicationIndexerSync`.
    pub name: Option<String>,
    /// Display name for the command, such as `Application Indexer Sync`.
    pub command_name: Option<String>,
    /// Progress or completion message reported by the command.
    pub message: Option<String>,
    /// Shared command options and metadata.
    pub body: Option<models::CommandName>,
    /// Scheduling priority assigned to the command.
    pub priority: Option<models::CommandPriority>,
    /// Current lifecycle status of the command.
    pub status: Option<models::CommandStatus>,
    /// UTC time when the command entered the queue.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub queued: Option<jiff::Timestamp>,
    /// UTC time when command execution began.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub started: Option<jiff::Timestamp>,
    /// UTC time when command execution ended.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub ended: Option<jiff::Timestamp>,
    /// Human-readable execution duration reported by Prowlarr.
    pub duration: Option<String>,
    /// Exception details when command execution failed.
    pub exception: Option<String>,
    /// Event that caused the command to run.
    pub trigger: Option<models::CommandTrigger>,
    /// User agent of the client that queued the command.
    pub client_user_agent: Option<String>,
    /// UTC time when the command last changed lifecycle state.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub state_change_time: Option<jiff::Timestamp>,
    /// Whether progress updates are sent to the queuing client.
    pub send_updates_to_client: Option<bool>,
    /// Whether completion updates the associated scheduled task's execution time.
    pub update_scheduled_task: Option<bool>,
    /// UTC time when this command type last executed.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_execution_time: Option<jiff::Timestamp>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
