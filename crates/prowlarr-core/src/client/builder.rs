//! Builds a [`ProwlarrClient`] from a base URL, an API key and time limits.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::HeaderValue;

use super::ProwlarrClient;
use super::http_transport::{HttpSettings, HttpTransport};
use super::prowlarr_client::Inner;
use super::transport::Transport;
use crate::error::ConfigError;
use crate::{BaseUrl, Error, ExposeSecret, Result, SecretString};

/// Default limit for a whole API request.
pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
/// Default limit for a request that moves a whole backup or log file.
pub(crate) const DEFAULT_TRANSFER_TIMEOUT: Duration = Duration::from_secs(300);

/// Configures and builds a [`ProwlarrClient`].
///
/// Start one with [`ProwlarrClient::builder`]. Only the API key is required;
/// the base URL defaults to `http://localhost:9696/`.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use prowlarr_core::{BaseUrl, ProwlarrClient, SecretString};
///
/// let client = ProwlarrClient::builder()
///     .base_url(BaseUrl::parse("https://prowlarr.example.test/prowlarr")?)
///     .api_key(SecretString::from("test-key"))
///     .timeout(Duration::from_secs(10))
///     .build()?;
///
/// assert!(format!("{client:?}").contains("https://prowlarr.example.test/prowlarr/"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use = "a builder does nothing until `build` is called"]
pub struct ProwlarrClientBuilder {
    base_url: BaseUrl,
    api_key: Option<SecretString>,
    timeout: Duration,
    transfer_timeout: Duration,
    http: Option<reqwest::Client>,
    #[cfg(feature = "test-util")]
    transport: Option<Arc<dyn Transport>>,
}

impl fmt::Debug for ProwlarrClientBuilder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProwlarrClientBuilder")
            .field("base_url", &self.base_url.as_str())
            .field("timeout", &self.timeout)
            .field("transfer_timeout", &self.transfer_timeout)
            .field("http_client", &self.http.is_some())
            .finish_non_exhaustive()
    }
}

impl Default for ProwlarrClientBuilder {
    fn default() -> Self {
        Self {
            base_url: BaseUrl::default(),
            api_key: None,
            timeout: DEFAULT_TIMEOUT,
            transfer_timeout: DEFAULT_TRANSFER_TIMEOUT,
            http: None,
            #[cfg(feature = "test-util")]
            transport: None,
        }
    }
}

impl ProwlarrClientBuilder {
    /// Sets the Prowlarr base URL. Routes are appended below its path.
    pub fn base_url(mut self, base_url: BaseUrl) -> Self {
        self.base_url = base_url;
        self
    }

    /// Sets the API key sent as `X-Api-Key` with every request.
    pub fn api_key(mut self, api_key: SecretString) -> Self {
        self.api_key = Some(api_key);
        self
    }

    /// Sets the limit for a whole API request. Defaults to 30 seconds.
    pub const fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets the limit for a request that moves a whole backup or log file.
    /// Defaults to 300 seconds.
    pub const fn transfer_timeout(mut self, transfer_timeout: Duration) -> Self {
        self.transfer_timeout = transfer_timeout;
        self
    }

    /// Sends requests through `http` instead of a client built for this
    /// [`ProwlarrClient`].
    ///
    /// The API key is then attached to each request as a sensitive header,
    /// and the request and transfer time limits still apply per request.
    /// Everything else, such as proxies and the connect timeout, is
    /// `http`'s own configuration.
    ///
    /// `http` must be built with
    /// `redirect(reqwest::redirect::Policy::none())`: reqwest keeps request
    /// headers when it follows a redirect to another origin, so a client that
    /// follows redirects can carry the API key there. This cannot be checked
    /// on a built `reqwest::Client`.
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// Sends every request through `transport` instead of over HTTP.
    ///
    /// The base URL, time limits and any HTTP client are then unused.
    #[cfg(feature = "test-util")]
    pub fn transport(mut self, transport: crate::testing::InMemory) -> Self {
        self.transport = Some(Arc::new(transport));
        self
    }

    /// Validates the API key and builds the client.
    ///
    /// # Errors
    ///
    /// Returns [`Error::MissingApiKey`] when no API key was set. Returns
    /// [`Error::Config`] with [`ConfigError::EmptyApiKey`] when the key is
    /// empty or only whitespace, and with [`ConfigError::InvalidApiKey`] when
    /// it is not a valid HTTP header value. Returns [`Error::Http`] when the
    /// HTTP client cannot be constructed.
    pub fn build(self) -> Result<ProwlarrClient> {
        let api_key = self.api_key.ok_or(Error::MissingApiKey)?;
        if api_key.expose_secret().trim().is_empty() {
            return Err(Error::Config(ConfigError::EmptyApiKey));
        }
        let mut key_header = HeaderValue::from_str(api_key.expose_secret())
            .map_err(|_invalid| Error::Config(ConfigError::InvalidApiKey))?;
        key_header.set_sensitive(true);
        let base_url = self.base_url.into_url();
        #[cfg(feature = "test-util")]
        let injected = self.transport;
        #[cfg(not(feature = "test-util"))]
        let injected: Option<Arc<dyn Transport>> = None;
        let transport = match injected {
            Some(transport) => transport,
            None => Arc::new(HttpTransport::new(HttpSettings {
                base_url: base_url.clone(),
                key_header,
                http: self.http,
                timeout: self.timeout,
                transfer_timeout: self.transfer_timeout,
            })?),
        };
        Ok(ProwlarrClient {
            inner: Arc::new(Inner {
                base_url,
                transport,
                api_key,
            }),
        })
    }
}
