//! Re-exports the client, its error type and the identifier newtypes.
//!
//! ```
//! use prowlarr_core::prelude::*;
//!
//! let client = ProwlarrClient::builder()
//!     .api_key(SecretString::from("test-key"))
//!     .build()?;
//! assert!(format!("{client:?}").contains("http://localhost:9696/"));
//! # Ok::<(), Error>(())
//! ```

pub use crate::models::{
    AppProfileId, ApplicationId, BackupId, CategoryId, CommandId, CustomFilterId,
    DevelopmentConfigId, DownloadClientConfigId, DownloadClientId, HealthId, HistoryId,
    HostConfigId, IndexerId, IndexerProxyId, IndexerStatsId, IndexerStatusId, LogFileId, LogId,
    NotificationId, Reference, ReleaseId, TagId, TaskId, UiConfigId, UpdateId,
};
pub use crate::{
    BaseUrl, Error, ExposeSecret, ForceSave, ForceTest, Method, ProwlarrClient,
    ProwlarrClientBuilder, Result, SecretString,
};
