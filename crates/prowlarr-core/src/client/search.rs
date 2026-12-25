//! Searches releases and submits selected releases to download clients.
//!
//! Build filters with [`SearchQuery`], then execute them through [`Search`].

use super::ProwlarrClient;
use super::request::RequestBody;
use super::route::Route;
use crate::Method;
use crate::Result;
use crate::models::{CategoryId, IndexerId, Offset, Release, SearchLimit, SearchType};

/// Builds validated filters for a Prowlarr release search.
///
/// # Examples
///
/// ```
/// use prowlarr_core::SearchQuery;
/// use prowlarr_core::models::{CategoryId, IndexerId, Offset, SearchLimit};
///
/// let indexer = IndexerId::new(7)?;
/// let query = SearchQuery::new("linux")
///     .indexer(indexer)
///     .category(CategoryId::new(2000)?)
///     .limit(25)
///     .offset(Offset::new(300)?);
///
/// assert_eq!(query.query.as_deref(), Some("linux"));
/// assert_eq!(query.indexer_ids, vec![indexer]);
/// assert_eq!(query.limit.map(SearchLimit::get), Some(25));
/// assert_eq!(query.offset.map(Offset::get), Some(300));
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
#[derive(Clone, Debug, Default)]
#[non_exhaustive]
pub struct SearchQuery {
    /// Optional free-form search text.
    pub query: Option<String>,
    /// Optional Prowlarr search kind sent as the `type` query parameter.
    pub search_type: Option<SearchType>,
    /// Ordered persisted indexers to query.
    pub indexer_ids: Vec<IndexerId>,
    /// Ordered Newznab category identifiers.
    pub categories: Vec<CategoryId>,
    /// Optional nonnegative result limit passed to Prowlarr; more releases can come back.
    pub limit: Option<SearchLimit>,
    /// Optional nonnegative result offset passed to Prowlarr.
    pub offset: Option<Offset>,
}

impl SearchQuery {
    /// Creates filters containing free-form search text.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: Some(query.into()),
            ..Self::default()
        }
    }

    /// Replaces the free-form search text.
    #[must_use]
    pub fn query(mut self, query: impl Into<String>) -> Self {
        self.query = Some(query.into());
        self
    }

    /// Sets the Prowlarr search kind sent as `type`.
    #[must_use]
    pub fn search_type(mut self, search_type: SearchType) -> Self {
        self.search_type = Some(search_type);
        self
    }

    /// Adds an indexer to search in caller order.
    #[must_use]
    pub fn indexer(mut self, id: IndexerId) -> Self {
        self.indexer_ids.push(id);
        self
    }

    /// Adds a Newznab category identifier in caller order.
    #[must_use]
    pub fn category(mut self, id: CategoryId) -> Self {
        self.categories.push(id);
        self
    }

    /// Sets the optional result limit passed to Prowlarr.
    ///
    /// Prowlarr passes it to every indexer it searches and does not trim the
    /// combined results. An indexer can ignore it, so more releases than the
    /// limit can come back.
    ///
    /// Accepts a [`SearchLimit`] or, for a literal, any `u8`.
    #[must_use]
    pub fn limit(mut self, limit: impl Into<SearchLimit>) -> Self {
        self.limit = Some(limit.into());
        self
    }

    /// Sets the optional result offset passed to Prowlarr.
    ///
    /// An indexer without paging returns nothing when the offset is above 0.
    ///
    /// Accepts an [`Offset`] or, for a literal, any `u8`.
    #[must_use]
    pub fn offset(mut self, offset: impl Into<Offset>) -> Self {
        self.offset = Some(offset.into());
        self
    }
}

/// Executes release searches and download-enqueue operations.
#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    client: &'a ProwlarrClient,
}

impl<'a> Search<'a> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self { client }
    }

    /// Contacts configured external indexers for releases matching the query.
    ///
    /// `GET /api/v1/search`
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
    /// This method is cancel safe for caller state. Dropping its future
    /// discards any partial response, but Prowlarr or an external indexer may
    /// continue work already started by the request.
    pub async fn search(&self, query: SearchQuery) -> Result<Vec<Release>> {
        let mut pairs = Vec::new();
        if let Some(value) = query.query {
            pairs.push(("query", value));
        }
        if let Some(value) = &query.search_type {
            pairs.push(("type", value.to_string()));
        }
        for value in &query.indexer_ids {
            pairs.push(("indexerIds", value.get().to_string()));
        }
        for value in &query.categories {
            pairs.push(("categories", value.get().to_string()));
        }
        if let Some(value) = query.limit {
            pairs.push(("limit", value.to_string()));
        }
        if let Some(value) = query.offset {
            pairs.push(("offset", value.to_string()));
        }
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/search"),
                &pairs,
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Grabs a release, which can enqueue a download in an external service.
    ///
    /// `POST /api/v1/search`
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
    /// This method is not cancel safe. Once the request is sent, Prowlarr may
    /// enqueue the download even if the future is dropped before returning.
    pub async fn grab(&self, release: &Release) -> Result<Release> {
        self.client
            .call(
                Method::POST,
                Route::fixed("/api/v1/search"),
                &[],
                RequestBody::json(release),
            )
            .await?
            .json()
    }

    /// Grabs releases, which can enqueue downloads in external services.
    ///
    /// `POST /api/v1/search/bulk`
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
    /// This method is not cancel safe. Once the request is sent, Prowlarr may
    /// enqueue some or all downloads even if the future is dropped.
    pub async fn grab_bulk(&self, releases: &[Release]) -> Result<Vec<Release>> {
        self.client
            .call(
                Method::POST,
                Route::fixed("/api/v1/search/bulk"),
                &[],
                RequestBody::json(releases),
            )
            .await?
            .json()
    }
}
