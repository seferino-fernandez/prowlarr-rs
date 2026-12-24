//! Options embedded in a queued Prowlarr command.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Carries command-specific options embedded in a queued [`Command`](models::Command).
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct CommandName {
    /// Whether progress updates are sent to the queuing client.
    pub send_updates_to_client: Option<bool>,
    /// Whether completion updates the associated scheduled task's execution time.
    pub update_scheduled_task: Option<bool>,
    /// Message shown when the command completes.
    pub completion_message: Option<String>,
    /// Whether the command needs access to the filesystem.
    pub requires_disk_access: Option<bool>,
    /// Whether the command must run without other commands.
    pub is_exclusive: Option<bool>,
    /// Whether another command of the same type may run concurrently.
    pub is_type_exclusive: Option<bool>,
    /// Stable command name used for dispatch.
    pub name: Option<String>,
    /// UTC time when this command type last executed.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_execution_time: Option<jiff::Timestamp>,
    /// UTC time when this command type last started.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_start_time: Option<jiff::Timestamp>,
    /// Event that caused the command to run.
    pub trigger: Option<models::CommandTrigger>,
    /// Whether Prowlarr suppresses status messages for the command.
    pub suppress_messages: Option<bool>,
    /// User agent of the client that queued the command.
    pub client_user_agent: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
