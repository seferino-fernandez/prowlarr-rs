//! Validated domain identifiers used by curated client interfaces.
//!
//! Persisted identifiers are positive. Optional model fields read Prowlarr's
//! unsaved-resource sentinel `0` as absent; list elements remain strictly positive.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use crate::Error;

pub(super) fn deserialize_optional_id<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    match Option::<i32>::deserialize(deserializer)? {
        None | Some(0) => Ok(None),
        Some(value) => {
            T::deserialize(serde::de::value::I32Deserializer::<D::Error>::new(value)).map(Some)
        }
    }
}

macro_rules! define_id {
    ($name:ident, $field:literal, $docs:literal) => {
        #[doc = $docs]
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        #[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
        #[cfg_attr(feature = "schema", schemars(inline))]
        pub struct $name(#[cfg_attr(feature = "schema", schemars(range(min = 1)))] i32);

        impl $name {
            /// Creates an identifier for an existing persisted resource.
            ///
            /// # Errors
            ///
            /// Returns [`Error::InvalidInput`] when `value` is zero or
            /// negative.
            pub fn new(value: i32) -> crate::Result<Self> {
                if value <= 0 {
                    return Err(Error::InvalidInput {
                        field: $field,
                        message: "must be positive for an existing resource".to_string(),
                    });
                }
                Ok(Self(value))
            }

            /// Returns the positive integer identifier.
            #[must_use]
            pub const fn get(self) -> i32 {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }

        impl std::str::FromStr for $name {
            type Err = Error;

            fn from_str(value: &str) -> Result<Self, Self::Err> {
                let value = value.parse::<i32>().map_err(|_| Error::InvalidInput {
                    field: $field,
                    message: "must be a positive 32-bit integer".to_string(),
                })?;
                Self::new(value)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                let value = i32::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

define_id!(
    IndexerId,
    "indexer_id",
    "Identifier of a persisted indexer."
);
define_id!(
    ApplicationId,
    "application_id",
    "Identifier of a persisted application."
);
define_id!(
    AppProfileId,
    "app_profile_id",
    "Identifier of a persisted application profile."
);
define_id!(
    IndexerProxyId,
    "indexer_proxy_id",
    "Identifier of a persisted indexer proxy."
);
define_id!(
    DownloadClientId,
    "download_client_id",
    "Identifier of a persisted download client."
);
define_id!(
    NotificationId,
    "notification_id",
    "Identifier of a persisted notification."
);
define_id!(
    CustomFilterId,
    "custom_filter_id",
    "Identifier of a persisted custom filter."
);
define_id!(
    DevelopmentConfigId,
    "development_config_id",
    "Identifier of persisted development configuration."
);
define_id!(
    DownloadClientConfigId,
    "download_client_config_id",
    "Identifier of persisted download-client configuration."
);
define_id!(
    HostConfigId,
    "host_config_id",
    "Identifier of persisted host configuration."
);
define_id!(
    UiConfigId,
    "ui_config_id",
    "Identifier of persisted UI configuration."
);
define_id!(BackupId, "backup_id", "Identifier of a persisted backup.");
define_id!(
    CommandId,
    "command_id",
    "Identifier of a persisted command."
);
define_id!(TagId, "tag_id", "Identifier of a persisted tag.");
define_id!(
    TaskId,
    "task_id",
    "Identifier of a persisted scheduled task."
);
define_id!(
    HistoryId,
    "history_id",
    "Identifier of a persisted history record."
);
define_id!(LogId, "log_id", "Identifier of a persisted log event.");
define_id!(LogFileId, "log_file_id", "Identifier of a listed log file.");
define_id!(UpdateId, "update_id", "Identifier of a listed update.");
define_id!(
    HealthId,
    "health_id",
    "Identifier of a health check result."
);
define_id!(
    IndexerStatusId,
    "indexer_status_id",
    "Identifier of a persisted indexer status record."
);
define_id!(
    IndexerStatsId,
    "indexer_stats_id",
    "Identifier of an indexer statistics report."
);
define_id!(
    ReleaseId,
    "release_id",
    "Identifier Prowlarr gives a search result."
);
define_id!(
    CategoryId,
    "category_id",
    "Newznab category number, such as `2000` for movies."
);
