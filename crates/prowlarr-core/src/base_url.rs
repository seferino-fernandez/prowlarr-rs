//! Validates the Prowlarr base URL every request is built from.

use std::fmt;
use std::str::FromStr;

use crate::error::ConfigError;

const DEFAULT_BASE_URL: &str = "http://localhost:9696";

/// Prowlarr API base URL that is valid by construction.
///
/// The only constructors, [`BaseUrl::parse`], [`FromStr`] and
/// [`TryFrom<url::Url>`], accept an absolute `http` or `https` URL that can
/// host API routes and carries no user info. They drop any query and
/// fragment and end the path with exactly one `/`, so API route segments
/// append below any path prefix.
///
/// # Examples
///
/// ```
/// use prowlarr_core::BaseUrl;
/// use prowlarr_core::error::ConfigError;
///
/// let url = BaseUrl::parse("https://prowlarr.example.test/root?x=1#top")?;
/// assert_eq!(url.as_str(), "https://prowlarr.example.test/root/");
/// assert!(matches!(
///     BaseUrl::parse("ftp://prowlarr.example.test"),
///     Err(ConfigError::BaseUrlNotHttp)
/// ));
/// assert!(matches!(
///     BaseUrl::parse("http://user:pass@prowlarr.example.test"),
///     Err(ConfigError::BaseUrlHasUserInfo)
/// ));
/// # Ok::<(), ConfigError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseUrl(url::Url);

impl BaseUrl {
    /// Parses and validates a base URL.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidBaseUrl`] when `input` is not a URL,
    /// [`ConfigError::BaseUrlNotHttp`] when it is not an `http` or `https`
    /// URL that can host API routes, and [`ConfigError::BaseUrlHasUserInfo`]
    /// when it carries a username or password.
    pub fn parse(input: &str) -> Result<Self, ConfigError> {
        url::Url::parse(input)
            .map_err(ConfigError::InvalidBaseUrl)
            .and_then(Self::try_from)
    }

    /// Returns the normalised URL.
    #[must_use]
    pub const fn as_url(&self) -> &url::Url {
        &self.0
    }

    /// Returns the normalised URL text, which always ends with `/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// Returns the normalised URL.
    #[must_use]
    pub fn into_url(self) -> url::Url {
        self.0
    }
}

impl TryFrom<url::Url> for BaseUrl {
    type Error = ConfigError;

    fn try_from(mut url: url::Url) -> Result<Self, ConfigError> {
        if url.cannot_be_a_base() || !matches!(url.scheme(), "http" | "https") {
            return Err(ConfigError::BaseUrlNotHttp);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(ConfigError::BaseUrlHasUserInfo);
        }
        url.path_segments_mut()
            .map_err(|()| ConfigError::BaseUrlNotHttp)?
            .pop_if_empty()
            .push("");
        url.set_query(None);
        url.set_fragment(None);
        Ok(Self(url))
    }
}

impl FromStr for BaseUrl {
    type Err = ConfigError;

    fn from_str(input: &str) -> Result<Self, ConfigError> {
        Self::parse(input)
    }
}

impl Default for BaseUrl {
    /// Returns `http://localhost:9696/`, the Prowlarr default.
    #[expect(
        clippy::expect_used,
        reason = "the hard-coded default is a valid HTTP base URL"
    )]
    fn default() -> Self {
        Self::parse(DEFAULT_BASE_URL).expect("valid default base URL")
    }
}

impl AsRef<str> for BaseUrl {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for BaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<BaseUrl> for url::Url {
    fn from(url: BaseUrl) -> Self {
        url.0
    }
}
