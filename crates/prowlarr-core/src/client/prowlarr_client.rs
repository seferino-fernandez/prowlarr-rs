//! Holds the shared [`ProwlarrClient`] and its workflow accessors.

use std::fmt;
use std::sync::Arc;

use super::transport::Transport;
use super::{
    Applications, Commands, DownloadClients, HistoryRecords, Indexers, Logs, Notifications,
    ProviderResource, ProwlarrClientBuilder, Resource, Resources, Search, Settings, System, Tags,
};
#[cfg(feature = "config")]
use crate::Result;
use crate::SecretString;
#[cfg(feature = "config")]
use crate::config::Config;

/// Shared, validated client for curated Prowlarr operations.
#[derive(Clone)]
pub struct ProwlarrClient {
    pub(super) inner: Arc<Inner>,
}

impl fmt::Debug for ProwlarrClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProwlarrClient")
            .field("base_url", &self.inner.base_url.as_str())
            .finish_non_exhaustive()
    }
}

impl ProwlarrClient {
    /// Starts a [`ProwlarrClientBuilder`].
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::{ProwlarrClient, SecretString};
    ///
    /// let client = ProwlarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    ///
    /// assert!(format!("{client:?}").contains("http://localhost:9696/"));
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    pub fn builder() -> ProwlarrClientBuilder {
        ProwlarrClientBuilder::default()
    }

    /// Builds an authenticated client from resolved configuration.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::{Config, ProwlarrClient, SecretString};
    ///
    /// let config = Config {
    ///     api_key: Some(SecretString::from("test-key")),
    ///     ..Config::default()
    /// };
    /// let client = ProwlarrClient::from_config(&config)?;
    ///
    /// assert!(format!("{client:?}").contains("http://localhost:9696/"));
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`ProwlarrClientBuilder::build`]:
    /// [`Error::MissingApiKey`](crate::Error::MissingApiKey) when `config` has
    /// no API key, and [`Error::Config`](crate::Error::Config) when the key is
    /// blank or not a valid HTTP header value.
    #[cfg(feature = "config")]
    pub fn from_config(config: &Config) -> Result<Self> {
        let builder = Self::builder()
            .base_url(config.base_url.clone())
            .timeout(config.http.timeout)
            .transfer_timeout(config.http.transfer_timeout);
        match &config.api_key {
            Some(api_key) => builder.api_key(api_key.clone()),
            None => builder,
        }
        .build()
    }

    /// Returns host, UI and download-client settings operations.
    #[must_use]
    pub const fn settings(&self) -> Settings<'_> {
        Settings::new(self)
    }

    /// Returns system status, health, restart, and shutdown operations.
    #[must_use]
    pub const fn system(&self) -> System<'_> {
        System::new(self)
    }

    /// Returns release search and download-enqueue operations.
    #[must_use]
    pub const fn search(&self) -> Search<'_> {
        Search::new(self)
    }

    /// Returns the shared reads and persistence operations for resource `R`.
    ///
    /// The named accessors such as [`ProwlarrClient::tags`] and
    /// [`ProwlarrClient::indexers`] return the same handle for their resource.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::models::Tag;
    /// use prowlarr_core::{ProwlarrClient, SecretString};
    ///
    /// let client = ProwlarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// let tags = client.resources::<Tag>();
    ///
    /// assert!(format!("{tags:?}").contains("Tag"));
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    #[must_use]
    pub const fn resources<R: Resource>(&self) -> Resources<'_, R> {
        Resources::new(self)
    }

    /// Returns the shared provider operations for resource `R`.
    ///
    /// This is [`ProwlarrClient::resources`] restricted to provider
    /// resources, whose handle also has schemas, tests, and actions. The named
    /// accessors such as [`ProwlarrClient::indexers`] return the same handle
    /// for their resource.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::models::Notification;
    /// use prowlarr_core::{ProwlarrClient, SecretString};
    ///
    /// let client = ProwlarrClient::builder()
    ///     .api_key(SecretString::from("test-key"))
    ///     .build()?;
    /// let notifications = client.providers::<Notification>();
    ///
    /// assert!(format!("{notifications:?}").contains("Notification"));
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    #[must_use]
    pub const fn providers<R: ProviderResource>(&self) -> Resources<'_, R> {
        Resources::new(self)
    }

    /// Returns indexer and nested indexer-proxy operations.
    #[must_use]
    pub const fn indexers(&self) -> Indexers<'_> {
        self.providers()
    }

    /// Returns application and nested application-profile operations.
    #[must_use]
    pub const fn applications(&self) -> Applications<'_> {
        self.providers()
    }

    /// Returns download-client operations.
    #[must_use]
    pub const fn download_clients(&self) -> DownloadClients<'_> {
        self.providers()
    }

    /// Returns notification operations.
    #[must_use]
    pub const fn notifications(&self) -> Notifications<'_> {
        self.providers()
    }

    /// Returns tag and tag-usage reads.
    #[must_use]
    pub const fn tags(&self) -> Tags<'_> {
        self.resources()
    }

    /// Returns paged, date-bounded, and per-indexer history reads.
    #[must_use]
    pub const fn history(&self) -> HistoryRecords<'_> {
        HistoryRecords::new(self)
    }

    /// Returns allowlisted background-command runs and command reads.
    #[must_use]
    pub const fn commands(&self) -> Commands<'_> {
        Commands::new(self)
    }

    /// Returns log-entry, log-file list, and log-file text reads.
    #[must_use]
    pub const fn logs(&self) -> Logs<'_> {
        Logs::new(self)
    }
}

pub(super) struct Inner {
    pub(super) base_url: url::Url,
    pub(super) transport: Arc<dyn Transport>,
    pub(super) api_key: SecretString,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_private_state_and_debug_shows_only_the_base_url() {
        let client = ProwlarrClient::builder()
            .api_key(SecretString::from("private-test-key"))
            .build()
            .unwrap();
        let cloned = client.clone();
        assert!(Arc::ptr_eq(&client.inner, &cloned.inner));
        let debug = format!("{client:?}");
        assert!(!debug.contains("api_key"));
        assert!(!debug.contains("private-test-key"));
        assert_eq!(
            debug,
            r#"ProwlarrClient { base_url: "http://localhost:9696/", .. }"#
        );
    }
}
