//! Request and response data exchanged with the Prowlarr API.
//!
//! Provider configuration is represented by [`Indexer`](crate::models::Indexer),
//! [`DownloadClient`](crate::models::DownloadClient),
//! [`Application`](crate::models::Application), and
//! [`Notification`](crate::models::Notification). Search responses use
//! [`Release`](crate::models::Release), while administrative endpoints return
//! models such as [`Command`](crate::models::Command),
//! [`SystemStatus`](crate::models::SystemStatus), and
//! [`Health`](crate::models::Health).
//!
//! JSON field names and enum values match Prowlarr's wire format. Nullable
//! properties use `Option<T>`: missing and JSON `null` both read as `None`.
//! `None` omits the property; `Some(value)` sends the value.
//!
//! A model of a response keeps every property Prowlarr sends. The ones it does
//! not define are in its `extra` field, an
//! [`UnknownFields`](crate::models::UnknownFields), and serialize back next to
//! the typed fields.
//!
//! # Examples
//!
//! Models created with `Default` omit optional properties until they are set:
//!
//! ```
//! use prowlarr_core::models::Tag;
//!
//! # fn main() -> Result<(), serde_json::Error> {
//! let mut tag = Tag::default();
//! assert_eq!(serde_json::to_value(&tag)?, serde_json::json!({}));
//!
//! tag.label = Some("movies".to_owned());
//! assert_eq!(serde_json::to_value(&tag)?, serde_json::json!({ "label": "movies" }));
//! # Ok(())
//! # }
//! ```
//!
//! Wire enums serialize to the spelling expected by Prowlarr:
//!
//! ```
//! use prowlarr_core::models::ApplyTags;
//!
//! # fn main() -> Result<(), serde_json::Error> {
//! assert_eq!(ApplyTags::default(), ApplyTags::Add);
//! assert_eq!(serde_json::to_string(&ApplyTags::Replace)?, r#""replace""#);
//! # Ok(())
//! # }
//! ```
//!
//! Persisted resources use validated identifiers at client boundaries:
//!
//! ```
//! use prowlarr_core::models::IndexerId;
//!
//! # fn main() -> prowlarr_core::Result<()> {
//! let id = IndexerId::new(42)?;
//! assert_eq!(id.get(), 42);
//! assert!(IndexerId::new(0).is_err());
//! # Ok(())
//! # }
//! ```
//!
//! Paging, limit, and offset query values are bounded the same way, with an
//! optional tighter `MAX` for adapters such as the MCP server:
//!
//! ```
//! use prowlarr_core::models::PageSize;
//!
//! # fn main() -> prowlarr_core::Result<()> {
//! assert_eq!(PageSize::<100>::new(100)?.get(), 100);
//! assert!(PageSize::<100>::new(101).is_err());
//! # Ok(())
//! # }
//! ```

mod secret_serde;
#[cfg(feature = "schema")]
mod timestamp_schema;
mod wire_enum;

#[cfg(feature = "schema")]
pub use self::timestamp_schema::TimestampSchema;

pub mod api_info;
pub use self::api_info::ApiInfo;
pub mod app_profile;
pub use self::app_profile::AppProfile;
pub mod application_bulk;
pub use self::application_bulk::ApplicationBulk;
pub mod application;
pub use self::application::Application;
pub mod application_sync_level;
pub use self::application_sync_level::ApplicationSyncLevel;
pub mod apply_tags;
pub use self::apply_tags::ApplyTags;
pub mod authentication_required_type;
pub use self::authentication_required_type::AuthenticationRequiredType;
pub mod authentication_type;
pub use self::authentication_type::AuthenticationType;
pub mod backup;
pub use self::backup::Backup;
pub mod backup_type;
pub use self::backup_type::BackupType;
pub mod book_search_param;
pub use self::book_search_param::BookSearchParam;
pub mod certificate_validation_type;
pub use self::certificate_validation_type::CertificateValidationType;
pub mod command_name;
pub use self::command_name::CommandName;
pub mod command_priority;
pub use self::command_priority::CommandPriority;
pub mod command;
pub use self::command::Command;
pub mod command_status;
pub use self::command_status::{CommandOutcome, CommandStatus};
pub mod command_trigger;
pub use self::command_trigger::CommandTrigger;
pub mod custom_filter;
pub use self::custom_filter::CustomFilter;
pub mod database_type;
pub use self::database_type::DatabaseType;
pub mod development_config;
pub use self::development_config::DevelopmentConfig;
pub mod download_client_bulk;
pub use self::download_client_bulk::DownloadClientBulk;
pub mod download_client_category;
pub use self::download_client_category::DownloadClientCategory;
pub mod download_client_config;
pub use self::download_client_config::DownloadClientConfig;
pub mod download_client;
pub use self::download_client::DownloadClient;
pub mod download_protocol;
pub use self::download_protocol::DownloadProtocol;
pub mod provider_field;
pub use self::provider_field::ProviderField;
pub mod provider_action_result;
pub use self::provider_action_result::ProviderActionResult;
pub mod provider_test;
pub use self::provider_test::{
    ProviderTestAllResult, ProviderTestResult, ProviderValidationFailure,
};
pub mod health_check_result;
pub use self::health_check_result::HealthCheckResult;
pub mod health;
pub use self::health::Health;
pub mod history_event_type;
pub use self::history_event_type::{HistoryEventFilter, HistoryEventType};
pub mod history;
pub use self::history::History;
pub mod history_page;
pub use self::history_page::HistoryPage;
pub mod host_config;
pub use self::host_config::HostConfig;
pub mod host_statistics;
pub use self::host_statistics::HostStatistics;
pub mod id;
pub use self::id::{
    AppProfileId, ApplicationId, BackupId, CategoryId, CommandId, CustomFilterId,
    DevelopmentConfigId, DownloadClientConfigId, DownloadClientId, HealthId, HistoryId,
    HostConfigId, IndexerId, IndexerProxyId, IndexerStatsId, IndexerStatusId, LogFileId, LogId,
    NotificationId, Reference, ReleaseId, TagId, TaskId, UiConfigId, UpdateId,
};
pub mod file_system;
pub use self::file_system::{
    FileSystemEntityType, FileSystemEntry, FileSystemResult, FileSystemType,
};
pub mod indexer_bulk;
pub use self::indexer_bulk::IndexerBulk;
pub mod indexer_capability;
pub use self::indexer_capability::IndexerCapability;
pub mod indexer_category;
pub use self::indexer_category::IndexerCategory;
pub mod indexer_privacy;
pub use self::indexer_privacy::IndexerPrivacy;
pub mod indexer_proxy;
pub use self::indexer_proxy::IndexerProxy;
pub mod indexer;
pub use self::indexer::Indexer;
pub mod indexer_statistics;
pub use self::indexer_statistics::IndexerStatistics;
pub mod indexer_stats;
pub use self::indexer_stats::IndexerStats;
pub mod indexer_status;
pub use self::indexer_status::IndexerStatus;
pub mod action_result;
pub use self::action_result::ActionResult;
pub mod localization_option;
pub use self::localization_option::LocalizationOption;
pub mod localization;
pub use self::localization::Localization;
pub mod lifecycle;
pub use self::lifecycle::{RestartResult, RestoreResult, ShutdownResult};
pub mod log_file;
pub use self::log_file::LogFile;
pub mod log;
pub use self::log::Log;
pub mod log_page;
pub use self::log_page::LogPage;
pub mod movie_search_param;
pub use self::movie_search_param::MovieSearchParam;
pub mod music_search_param;
pub use self::music_search_param::MusicSearchParam;
pub mod notification;
pub use self::notification::Notification;
pub mod ping;
pub use self::ping::Ping;
pub mod privacy_level;
pub use self::privacy_level::PrivacyLevel;
pub mod query_value;
pub use self::query_value::{
    HistoryLimit, Offset, Page, PageSize, SearchLimit, TriageHistoryLimit,
};
pub mod record_page;
pub use self::record_page::RecordPage;
pub mod provider_message;
pub use self::provider_message::ProviderMessage;
pub mod provider_message_type;
pub use self::provider_message_type::ProviderMessageType;
pub mod proxy_type;
pub use self::proxy_type::ProxyType;
pub mod release;
pub use self::release::Release;
pub mod runtime_mode;
pub use self::runtime_mode::RuntimeMode;
pub mod search_param;
pub use self::search_param::SearchParam;
pub mod select_option;
pub use self::select_option::SelectOption;
pub mod sort_direction;
pub use self::sort_direction::SortDirection;
pub mod system_status;
pub use self::system_status::SystemStatus;
pub mod tag_details;
pub use self::tag_details::TagDetails;
pub mod tag;
pub use self::tag::Tag;
pub mod task;
pub use self::task::Task;
pub mod tv_search_param;
pub use self::tv_search_param::TvSearchParam;
pub mod ui_config;
pub use self::ui_config::UiConfig;
pub mod unknown_fields;
pub(crate) use self::unknown_fields::MaskUnknownFields;
pub use self::unknown_fields::UnknownFields;
pub mod update_changes;
pub use self::update_changes::UpdateChanges;
pub mod update_mechanism;
pub use self::update_mechanism::UpdateMechanism;
pub mod update;
pub use self::update::Update;
pub mod user_agent_statistics;
pub use self::user_agent_statistics::UserAgentStatistics;

mod log_file_name;
pub use log_file_name::LogFileName;

mod log_level;
pub use log_level::LogLevel;

mod backup_upload;
pub use backup_upload::BackupUpload;

mod command_request;
pub use command_request::CommandRequest;

mod search_type;
pub use search_type::SearchType;
