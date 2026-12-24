//! Filesystem entries returned by Prowlarr's remote path browser.

use serde::{Deserialize, Serialize};

super::wire_enum::wire_enum! {
    open
    /// Kind of filesystem entry returned by Prowlarr.
    #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
    #[derive(Clone, Debug, Eq, PartialEq)]
    pub enum FileSystemEntityType {
        /// Link to the parent directory.
        Parent => "parent",
        /// Mounted drive or volume.
        Drive => "drive",
        /// Directory entry.
        Folder => "folder",
        /// File entry.
        File => "file",
    }
}

/// One filesystem browser entry.
#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemEntry {
    /// Entry kind.
    pub r#type: FileSystemEntityType,
    /// Display basename.
    pub name: String,
    /// Full remote path returned by Prowlarr.
    pub path: String,
    /// File extension when the entry is a file.
    pub extension: Option<String>,
    /// Non-negative byte size; directories normally report zero.
    pub size: u64,
    /// Last modification time in UTC when available.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub last_modified: Option<jiff::Timestamp>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}

/// Result of browsing a remote filesystem path.
#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemResult {
    /// Parent path, absent at the filesystem root.
    pub parent: Option<String>,
    /// Child directories and drives.
    #[serde(default)]
    pub directories: Vec<FileSystemEntry>,
    /// Child files when requested.
    #[serde(default)]
    pub files: Vec<FileSystemEntry>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}

/// Response from the filesystem type probe.
#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSystemType {
    /// Detected entity kind; Prowlarr returns `file` or `folder` here.
    pub r#type: FileSystemEntityType,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: super::UnknownFields,
}
