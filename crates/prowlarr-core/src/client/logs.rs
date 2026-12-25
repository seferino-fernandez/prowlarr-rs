//! Reads paged log entries, the log-file list, and log-file text.
//!
//! Log entries and file text can contain paths, URLs, provider responses, and
//! credentials. These reads return them as Prowlarr sent them.

use super::ProwlarrClient;
use super::request::RequestBody;
use super::route::Route;
use crate::Method;
use crate::models::{LogFile, LogFileName, LogLevel, LogPage, Page, PageSize, SortDirection};

/// Builds optional paging and severity filters for log-entry reads.
///
/// # Examples
///
/// ```
/// use prowlarr_core::{LogLevel, LogQuery};
/// use prowlarr_core::models::{Page, PageSize, SortDirection};
///
/// let query = LogQuery::default()
///     .page(Page::new(2)?)
///     .page_size(PageSize::new(50)?)
///     .sort_direction(SortDirection::Descending)
///     .level(LogLevel::Warn);
///
/// assert_eq!(query.page.map(Page::get), Some(2));
/// assert_eq!(query.page_size.map(PageSize::get), Some(50));
/// assert_eq!(query.sort_direction, Some(SortDirection::Descending));
/// assert_eq!(query.level, Some(LogLevel::Warn));
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct LogQuery {
    /// One-based page number when supplied.
    pub page: Option<Page>,
    /// Positive records per page when supplied.
    pub page_size: Option<PageSize>,
    /// Sort direction when supplied.
    pub sort_direction: Option<SortDirection>,
    /// Cumulative severity filter when supplied.
    pub level: Option<LogLevel>,
}

impl LogQuery {
    /// Sets the one-based page number.
    #[must_use]
    pub const fn page(mut self, value: Page) -> Self {
        self.page = Some(value);
        self
    }

    /// Sets the number of records per page.
    #[must_use]
    pub const fn page_size(mut self, value: PageSize) -> Self {
        self.page_size = Some(value);
        self
    }

    /// Sets the sort direction.
    #[must_use]
    pub fn sort_direction(mut self, value: SortDirection) -> Self {
        self.sort_direction = Some(value);
        self
    }

    /// Sets the most verbose severity to include.
    #[must_use]
    pub const fn level(mut self, value: LogLevel) -> Self {
        self.level = Some(value);
        self
    }
}

/// Provides log-entry, log-file list, and log-file text reads.
#[derive(Clone, Copy, Debug)]
pub struct Logs<'a> {
    client: &'a ProwlarrClient,
}

impl<'a> Logs<'a> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self { client }
    }

    /// Reads one page of log entries for the optional filters.
    ///
    /// `GET /api/v1/log`
    ///
    /// Prowlarr returns an empty page when its log database is disabled.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn list(&self, query: LogQuery) -> crate::Result<LogPage> {
        let mut pairs = Vec::new();
        if let Some(value) = query.page {
            pairs.push(("page", value.to_string()));
        }
        if let Some(value) = query.page_size {
            pairs.push(("pageSize", value.to_string()));
        }
        if let Some(value) = &query.sort_direction {
            pairs.push(("sortDirection", value.to_string()));
        }
        if let Some(value) = query.level {
            pairs.push(("level", value.to_string()));
        }
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/log"),
                &pairs,
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Lists the regular log files.
    ///
    /// `GET /api/v1/log/file`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn files(&self) -> crate::Result<Vec<LogFile>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/log/file"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads one regular log file as text, unchanged.
    ///
    /// `GET /api/v1/log/file/{filename}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or transfer limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, and [`crate::Error::Api`] for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn file(&self, filename: &LogFileName) -> crate::Result<String> {
        self.client
            .call(
                Method::GET,
                Route::new("/api/v1/log/file/{filename}", [filename.as_str()]).transfer(),
                &[],
                RequestBody::None,
            )
            .await?
            .text()
    }
    /// Lists updater log files.
    ///
    /// `GET /api/v1/log/file/update`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when
    /// a successful response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn update_files(&self) -> crate::Result<Vec<LogFile>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/log/file/update"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads an updater log file as text, unchanged.
    ///
    /// `GET /api/v1/log/file/update/{filename}`
    ///
    /// Invalid UTF-8 bytes in a successful response are replaced lossily.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or transfer limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::RateLimited`] for HTTP 429, and [`crate::Error::Api`]
    /// for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn update_file(&self, filename: &LogFileName) -> crate::Result<String> {
        self.client
            .call(
                Method::GET,
                Route::new("/api/v1/log/file/update/{filename}", [filename.as_str()]).transfer(),
                &[],
                RequestBody::None,
            )
            .await?
            .text()
    }
}
