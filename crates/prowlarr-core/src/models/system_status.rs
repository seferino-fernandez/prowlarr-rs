//! Runtime and build information reported by Prowlarr.
//!
//! Nullable properties treat missing values and JSON `null` alike.

use crate::models;
use serde::{Deserialize, Serialize};

#[serde_with::skip_serializing_none]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
/// Reports build, runtime, database, platform, and package information.
///
/// Missing fields and JSON `null` both become `None`, which is omitted on write.
pub struct SystemStatus {
    /// Application name reported by the running instance.
    pub app_name: Option<String>,
    /// User-configured name of the Prowlarr instance.
    pub instance_name: Option<String>,
    /// Prowlarr application version.
    pub version: Option<String>,
    /// UTC time when this application build was produced.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub build_time: Option<jiff::Timestamp>,
    /// Whether this is a debug build.
    pub is_debug: Option<bool>,
    /// Whether the process is running in the production environment.
    pub is_production: Option<bool>,
    /// Whether the process has administrative operating-system privileges.
    pub is_admin: Option<bool>,
    /// Whether the process can interact with a logged-in desktop user.
    pub is_user_interactive: Option<bool>,
    /// Directory containing the Prowlarr application files.
    pub startup_path: Option<String>,
    /// Directory containing Prowlarr's persistent application data.
    pub app_data: Option<String>,
    /// Operating-system name.
    pub os_name: Option<String>,
    /// Operating-system version.
    pub os_version: Option<String>,
    /// Whether Prowlarr runs on the `.NET Core` runtime.
    pub is_net_core: Option<bool>,
    /// Whether the host operating system is Linux.
    pub is_linux: Option<bool>,
    /// Whether the host operating system is macOS.
    pub is_osx: Option<bool>,
    /// Whether the host operating system is Windows.
    pub is_windows: Option<bool>,
    /// Whether Prowlarr detected a Docker container environment.
    pub is_docker: Option<bool>,
    /// Whether Prowlarr detected that it runs inside a container.
    pub is_containerized: Option<bool>,
    /// Process hosting mode.
    pub mode: Option<models::RuntimeMode>,
    /// Update branch selected by the instance.
    pub branch: Option<String>,
    /// Database backend used by the instance.
    pub database_type: Option<models::DatabaseType>,
    /// Database server or library version.
    pub database_version: Option<String>,
    /// Authentication method configured for the UI and API.
    pub authentication: Option<models::AuthenticationType>,
    /// Latest database migration applied to the instance.
    pub migration_version: Option<i32>,
    /// Path prefix under which Prowlarr serves HTTP requests.
    pub url_base: Option<String>,
    /// Version of the `.NET` runtime hosting Prowlarr.
    pub runtime_version: Option<String>,
    /// Name of the `.NET` runtime hosting Prowlarr.
    pub runtime_name: Option<String>,
    /// UTC time when the Prowlarr process started.
    #[cfg_attr(feature = "schema", schemars(with = "Option<super::TimestampSchema>"))]
    pub start_time: Option<jiff::Timestamp>,
    /// Version reported by the installed package.
    pub package_version: Option<String>,
    /// Author of the installed package.
    pub package_author: Option<String>,
    /// Mechanism responsible for updating the installed package.
    pub package_update_mechanism: Option<models::UpdateMechanism>,
    /// Human-readable details about how the package is updated.
    pub package_update_mechanism_message: Option<String>,
    /// Keeps the properties this client does not model. They are not typed
    /// API.
    #[serde(flatten)]
    pub extra: models::UnknownFields,
}
