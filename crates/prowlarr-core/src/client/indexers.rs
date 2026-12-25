//! Adds indexer-only diagnostics and the nested indexer-proxy workflow.
//!
//! [`Indexers`] gets the shared provider operations from
//! [`Resources`](super::Resources). This module adds aggregate statistics,
//! runtime status, triage, and default categories. Use [`Indexers::proxies`]
//! to access the nested [`IndexerProxies`] workflow,
//! [`IndexerStatisticsQuery`] to build typed statistics filters, and
//! [`IndexerTriageQuery`] to triage every configured indexer.

use jiff::Timestamp;
use jiff::tz::Offset;

use super::history::HistoryRecords;
use super::indexer_triage::{self, IndexerTriage, IndexerTriageQuery};
use super::providers::{IndexerProxies, Indexers};
use super::request::RequestBody;
use super::route::Route;
use super::system::System;
use crate::Method;
use crate::models::{
    DownloadProtocol, IndexerCategory, IndexerId, IndexerStats, IndexerStatus, TagId,
};
use crate::{Error, Result};

/// Builds validated filters for aggregate indexer statistics.
///
/// # Examples
///
/// ```
/// use prowlarr_core::IndexerStatisticsQuery;
/// use prowlarr_core::models::{DownloadProtocol, IndexerId};
///
/// let indexer = IndexerId::new(7)?;
/// let query = IndexerStatisticsQuery::default()
///     .indexer(indexer)
///     .protocol(DownloadProtocol::Usenet);
///
/// assert_eq!(query.indexers, vec![indexer]);
/// assert_eq!(query.protocols, vec![DownloadProtocol::Usenet]);
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct IndexerStatisticsQuery {
    /// Optional inclusive UTC range start.
    pub start_date: Option<Timestamp>,
    /// Optional inclusive UTC range end.
    pub end_date: Option<Timestamp>,
    /// Ordered persisted indexers included in the report.
    pub indexers: Vec<IndexerId>,
    /// Ordered download protocols included in the report.
    pub protocols: Vec<DownloadProtocol>,
    /// Ordered persisted tags included in the report.
    pub tags: Vec<TagId>,
}

impl IndexerStatisticsQuery {
    /// Sets the optional inclusive UTC range start.
    #[must_use]
    pub fn start_date(mut self, value: Timestamp) -> Self {
        self.start_date = Some(value);
        self
    }

    /// Sets the optional inclusive UTC range end.
    #[must_use]
    pub fn end_date(mut self, value: Timestamp) -> Self {
        self.end_date = Some(value);
        self
    }

    /// Adds a persisted indexer in caller order.
    #[must_use]
    pub fn indexer(mut self, value: IndexerId) -> Self {
        self.indexers.push(value);
        self
    }

    /// Adds a download protocol in caller order.
    #[must_use]
    pub fn protocol(mut self, value: DownloadProtocol) -> Self {
        self.protocols.push(value);
        self
    }

    /// Adds a persisted tag in caller order.
    #[must_use]
    pub fn tag(mut self, value: TagId) -> Self {
        self.tags.push(value);
        self
    }
}

fn joined<T: std::fmt::Display>(values: &[T]) -> Option<String> {
    (!values.is_empty()).then(|| {
        values
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(",")
    })
}

impl<'a> Indexers<'a> {
    /// Returns the nested configured indexer-proxy workflow.
    #[must_use]
    pub const fn proxies(&self) -> IndexerProxies<'a> {
        IndexerProxies::new(self.client)
    }

    /// Reads the status of the indexers that Prowlarr is backing off from
    /// after failures. An indexer that works has no record.
    ///
    /// `GET /api/v1/indexerstatus`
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
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn status(&self) -> Result<Vec<IndexerStatus>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/indexerstatus"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads aggregate indexer statistics for the optional typed filters.
    ///
    /// `GET /api/v1/indexerstats`
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when `start_date` is later than
    /// `end_date`, [`Error::Http`] for transport failures, [`Error::Timeout`]
    /// when Prowlarr does not answer within the connect or request limit,
    /// [`Error::Redirected`] for HTTP 3xx, [`Error::Authentication`] for HTTP
    /// 401, [`Error::Forbidden`] for HTTP 403, [`Error::RateLimited`] for HTTP
    /// 429, [`Error::Api`] for other non-success statuses, and
    /// [`Error::Deserialization`] when a successful response does not match its
    /// documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn statistics(&self, query: IndexerStatisticsQuery) -> Result<IndexerStats> {
        if let (Some(start), Some(end)) = (&query.start_date, &query.end_date)
            && start > end
        {
            return Err(Error::InvalidInput {
                field: "start_date",
                message: "must not be later than end_date".to_string(),
            });
        }

        let mut pairs = Vec::new();
        if let Some(value) = &query.start_date {
            pairs.push((
                "startDate",
                value.display_with_offset(Offset::UTC).to_string(),
            ));
        }
        if let Some(value) = &query.end_date {
            pairs.push((
                "endDate",
                value.display_with_offset(Offset::UTC).to_string(),
            ));
        }
        if let Some(value) = joined(&query.indexers) {
            pairs.push(("indexers", value));
        }
        if let Some(value) = joined(&query.protocols) {
            pairs.push(("protocols", value));
        }
        if let Some(value) = joined(&query.tags) {
            pairs.push(("tags", value));
        }
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/indexerstats"),
                &pairs,
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads every configured indexer's status, health, windowed statistics,
    /// and bounded recent history, then returns one verdict per indexer.
    ///
    /// `GET /api/v1/indexer`, `GET /api/v1/indexerstatus`, `GET /api/v1/health`,
    /// `GET /api/v1/indexerstats`, and `GET /api/v1/history/indexer`
    ///
    /// History is read only for indexers whose verdict is not
    /// [`IndexerVerdict::Healthy`](super::IndexerVerdict::Healthy), and every
    /// history request sends `limit`. The workflow never tests indexers, so it
    /// does not contact their external services.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use jiff::Timestamp;
    /// use prowlarr_core::{Config, ConfigOverrides, IndexerTriageQuery, ProwlarrClient};
    ///
    /// # async fn run() -> prowlarr_core::Result<()> {
    /// let client = ProwlarrClient::from_config(&Config::load(None, &ConfigOverrides::default())?)?;
    /// let report = client
    ///     .indexers()
    ///     .triage(IndexerTriageQuery::new(Timestamp::now()))
    ///     .await?;
    ///
    /// for entry in &report.indexers {
    ///     println!("{:?}: {}", entry.name, entry.verdict);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when the window start is later than its
    /// end, or when the window end is too early to start a 24-hour window
    /// before it; no request is sent in any of these cases. Returns
    /// [`Error::Http`] for transport failures, [`Error::Timeout`] when Prowlarr
    /// does not answer within the connect or request limit,
    /// [`Error::Redirected`] for HTTP 3xx, [`Error::Authentication`] for HTTP
    /// 401, [`Error::Forbidden`] for HTTP 403, [`Error::RateLimited`] for HTTP
    /// 429, [`Error::Api`] for other non-success statuses, and
    /// [`Error::Deserialization`] when a successful response does not match its
    /// documented JSON shape.
    ///
    /// When several requests fail, the first failure is returned.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future only discards the responses.
    pub async fn triage(&self, query: IndexerTriageQuery) -> Result<IndexerTriage> {
        indexer_triage::run(
            *self,
            System::new(self.client),
            HistoryRecords::new(self.client),
            query,
        )
        .await
    }

    /// Reads Prowlarr's default Newznab category tree.
    ///
    /// `GET /api/v1/indexer/categories`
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
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn default_categories(&self) -> Result<Vec<IndexerCategory>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/indexer/categories"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }
}
