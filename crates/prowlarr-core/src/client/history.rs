//! Reads paged history, history since a date, and one indexer's history.
//!
//! [`HistoryRecords`] owns the history reads. Use [`HistoryQuery`] to build
//! typed paged-history filters.

use jiff::Timestamp;
use jiff::tz::Offset;

use super::ProwlarrClient;
use super::request::{RequestBody, Response};
use super::route::Route;
use crate::Method;
use crate::models::{
    History, HistoryEventFilter, HistoryLimit, HistoryPage, IndexerId, Page, PageSize, RecordPage,
    SortDirection,
};

/// Builds typed filters for paged history.
///
/// Upstream sorts history only by date, so the query has no sort key.
///
/// # Examples
///
/// ```
/// use prowlarr_core::HistoryQuery;
/// use prowlarr_core::models::{HistoryEventFilter, IndexerId, PageSize};
///
/// let indexer = IndexerId::new(7)?;
/// let query = HistoryQuery::default()
///     .page_size(PageSize::new(50)?)
///     .event_type(HistoryEventFilter::ReleaseGrabbed)
///     .indexer(indexer);
///
/// assert_eq!(query.page_size.map(PageSize::get), Some(50));
/// assert_eq!(query.event_types, vec![HistoryEventFilter::ReleaseGrabbed]);
/// assert_eq!(query.indexers, vec![indexer]);
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct HistoryQuery {
    /// Optional one-based page number.
    pub page: Option<Page>,
    /// Optional positive number of records per page.
    pub page_size: Option<PageSize>,
    /// Optional date sort direction.
    pub sort_direction: Option<SortDirection>,
    /// Ordered event types included in the page.
    pub event_types: Vec<HistoryEventFilter>,
    /// Optional success filter.
    pub successful: Option<bool>,
    /// Optional download identifier.
    pub download_id: Option<String>,
    /// Ordered persisted indexers included in the page.
    pub indexers: Vec<IndexerId>,
}

impl HistoryQuery {
    /// Sets the optional one-based page number.
    #[must_use]
    pub const fn page(mut self, value: Page) -> Self {
        self.page = Some(value);
        self
    }

    /// Sets the optional positive number of records per page.
    #[must_use]
    pub const fn page_size(mut self, value: PageSize) -> Self {
        self.page_size = Some(value);
        self
    }

    /// Sets the optional date sort direction.
    #[must_use]
    pub fn sort_direction(mut self, value: SortDirection) -> Self {
        self.sort_direction = Some(value);
        self
    }

    /// Adds an event type in caller order.
    #[must_use]
    pub fn event_type(mut self, value: HistoryEventFilter) -> Self {
        self.event_types.push(value);
        self
    }

    /// Sets the optional success filter.
    #[must_use]
    pub const fn successful(mut self, value: bool) -> Self {
        self.successful = Some(value);
        self
    }

    /// Sets the optional download identifier.
    #[must_use]
    pub fn download_id(mut self, value: impl Into<String>) -> Self {
        self.download_id = Some(value.into());
        self
    }

    /// Adds a persisted indexer in caller order.
    #[must_use]
    pub fn indexer(mut self, value: IndexerId) -> Self {
        self.indexers.push(value);
        self
    }
}

/// Provides paged, date-bounded, and per-indexer history reads.
#[derive(Clone, Copy, Debug)]
pub struct HistoryRecords<'a> {
    client: &'a ProwlarrClient,
}

impl<'a> HistoryRecords<'a> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self { client }
    }

    /// Reads one page of history for the optional typed filters.
    ///
    /// `GET /api/v1/history`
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
    pub async fn list(&self, query: HistoryQuery) -> crate::Result<HistoryPage> {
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
        for value in &query.event_types {
            pairs.push(("eventType", value.code().to_string()));
        }
        if let Some(value) = query.successful {
            pairs.push(("successful", value.to_string()));
        }
        if let Some(value) = query.download_id {
            pairs.push(("downloadId", value));
        }
        for value in &query.indexers {
            pairs.push(("indexerIds", value.get().to_string()));
        }
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/history"),
                &pairs,
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads history recorded at or after `date`, optionally for one event
    /// type, oldest first.
    ///
    /// `GET /api/v1/history/since`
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
    pub async fn since(
        &self,
        date: Timestamp,
        event_type: Option<HistoryEventFilter>,
    ) -> crate::Result<Vec<History>> {
        self.since_response(date, event_type).await?.json()
    }

    /// Reads one page of the history recorded at or after `date`, optionally
    /// for one event type, oldest first.
    ///
    /// `GET /api/v1/history/since`
    ///
    /// Prowlarr has no paging for this route and always sends every record.
    /// Only the records on the page are decoded, which makes this much cheaper
    /// than [`Self::since`] for a long history.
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
    /// a successful response is not a JSON array or a record on the page does
    /// not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn since_page(
        &self,
        date: Timestamp,
        event_type: Option<HistoryEventFilter>,
        page: Page,
        page_size: PageSize,
    ) -> crate::Result<RecordPage<History>> {
        self.since_response(date, event_type)
            .await?
            .json_page(page, page_size, |_| true)
    }

    async fn since_response(
        &self,
        date: Timestamp,
        event_type: Option<HistoryEventFilter>,
    ) -> crate::Result<Response> {
        let mut pairs = vec![("date", date.display_with_offset(Offset::UTC).to_string())];
        if let Some(value) = event_type {
            pairs.push(("eventType", value.to_string()));
        }
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/history/since"),
                &pairs,
                RequestBody::None,
            )
            .await
    }

    /// Reads at most `limit` recent history records for one persisted indexer,
    /// optionally for one event type.
    ///
    /// `GET /api/v1/history/indexer`
    ///
    /// Upstream loads every record for the indexer before truncating, so this
    /// method always sends `limit`.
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
    pub async fn for_indexer(
        &self,
        indexer: IndexerId,
        limit: HistoryLimit,
        event_type: Option<HistoryEventFilter>,
    ) -> crate::Result<Vec<History>> {
        let mut pairs = vec![("indexerId", indexer.get().to_string())];
        if let Some(value) = event_type {
            pairs.push(("eventType", value.to_string()));
        }
        pairs.push(("limit", limit.to_string()));
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/history/indexer"),
                &pairs,
                RequestBody::None,
            )
            .await?
            .json()
    }
}
