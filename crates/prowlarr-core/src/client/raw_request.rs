//! Sends a request the typed handles do not cover.

use std::borrow::Cow;
use std::fmt;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::ProwlarrClient;
use super::request::{RequestBody, Response};
use super::route::Route;
use crate::{Error, Method, Result};

/// A request to any Prowlarr path, built by [`ProwlarrClient::request`].
///
/// It goes through the same path as every typed call: each path segment is
/// percent-encoded and an empty, `.` or `..` segment is refused before any
/// I/O; error bodies are capped and have the API key and the JSON body's
/// secrets masked; and tracing and [`Error::Deserialization`] name the route
/// `(raw)`, never the path. A response is returned as Prowlarr sent it:
/// unlike the typed models, nothing in a successful body is masked.
///
/// # Examples
///
/// ```no_run
/// use prowlarr_core::models::Tag;
/// use prowlarr_core::{Method, ProwlarrClient, SecretString};
///
/// # async fn run() -> prowlarr_core::Result<()> {
/// let client = ProwlarrClient::builder()
///     .api_key(SecretString::from("test-key"))
///     .build()?;
/// let tags = client
///     .request(Method::GET, ["api", "v1", "tag"])
///     .send::<Vec<Tag>>()
///     .await?;
/// # drop(tags);
/// # Ok(())
/// # }
/// ```
#[must_use = "a Request sends nothing until a send method is awaited"]
pub struct Request<'a> {
    client: &'a ProwlarrClient,
    method: Method,
    segments: Vec<Cow<'static, str>>,
    query: Result<Vec<(String, String)>>,
    body: RequestBody,
}

impl fmt::Debug for Request<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Request")
            .field("method", &self.method)
            .field("segments", &self.segments)
            .finish_non_exhaustive()
    }
}

impl<'a> Request<'a> {
    pub(super) fn new(
        client: &'a ProwlarrClient,
        method: Method,
        segments: Vec<Cow<'static, str>>,
    ) -> Self {
        Self {
            client,
            method,
            segments,
            query: Ok(Vec::new()),
            body: RequestBody::None,
        }
    }

    /// Appends the pairs `query` serializes to, in order, after any earlier
    /// pairs.
    ///
    /// `query` is anything `serde_urlencoded` accepts: a struct with scalar
    /// fields, or a slice or array of key-value pairs. A query that cannot be
    /// serialized is reported by the send method as [`Error::InvalidInput`],
    /// and no request is sent.
    pub fn query<Q: Serialize + ?Sized>(mut self, query: &Q) -> Self {
        if let Ok(pairs) = &mut self.query {
            match serde_urlencoded::to_string(query) {
                Ok(encoded) => pairs.extend(
                    url::form_urlencoded::parse(encoded.as_bytes())
                        .map(|(key, value)| (key.into_owned(), value.into_owned())),
                ),
                Err(_unserializable) => {
                    self.query = Err(Error::InvalidInput {
                        field: "query",
                        message: "cannot be serialized as query pairs".to_string(),
                    });
                }
            }
        }
        self
    }

    /// Sends `body` serialized as JSON, replacing any earlier body.
    ///
    /// A body that cannot be serialized is reported by the send method as
    /// [`Error::InvalidInput`], and no request is sent.
    pub fn json<B: Serialize + ?Sized>(mut self, body: &B) -> Self {
        self.body = RequestBody::json(body);
        self
    }

    /// Sends the request and decodes the JSON response body as `T`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any I/O for a refused path
    /// segment or a query or body that cannot be serialized,
    /// [`Error::Http`] for transport failures, [`Error::Timeout`] when
    /// Prowlarr does not answer within the connect or request limit,
    /// [`Error::Redirected`] for HTTP 3xx, [`Error::Authentication`] for
    /// HTTP 401, [`Error::Forbidden`] for HTTP 403, [`Error::RateLimited`]
    /// for HTTP 429, [`Error::Api`] for other non-success statuses, and
    /// [`Error::Deserialization`] when the body is not a `T`.
    ///
    /// # Cancel safety
    ///
    /// Cancel safety depends on the HTTP method and endpoint. Dropping the
    /// future stops local response handling and leaves the client usable; a
    /// read can be retried, while a write that has already been sent may
    /// still take effect on Prowlarr (see [`Error::outcome_unknown`]).
    pub async fn send<T: DeserializeOwned>(self) -> Result<T> {
        self.response().await?.decode()
    }

    /// Sends the request and accepts any successful response, ignoring its
    /// body.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any I/O for a refused path
    /// segment or a query or body that cannot be serialized,
    /// [`Error::Http`] for transport failures, [`Error::Timeout`] when
    /// Prowlarr does not answer within the connect or request limit,
    /// [`Error::Redirected`] for HTTP 3xx, [`Error::Authentication`] for
    /// HTTP 401, [`Error::Forbidden`] for HTTP 403, [`Error::RateLimited`]
    /// for HTTP 429, and [`Error::Api`] for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// Cancel safety depends on the HTTP method and endpoint. Dropping the
    /// future stops local response handling and leaves the client usable; a
    /// read can be retried, while a write that has already been sent may
    /// still take effect on Prowlarr (see [`Error::outcome_unknown`]).
    pub async fn send_empty(self) -> Result<()> {
        self.response().await?.empty()
    }

    /// Sends the request and returns the successful response body as sent.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any I/O for a refused path
    /// segment or a query or body that cannot be serialized,
    /// [`Error::Http`] for transport failures, [`Error::Timeout`] when
    /// Prowlarr does not answer within the connect or request limit,
    /// [`Error::Redirected`] for HTTP 3xx, [`Error::Authentication`] for
    /// HTTP 401, [`Error::Forbidden`] for HTTP 403, [`Error::RateLimited`]
    /// for HTTP 429, and [`Error::Api`] for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// Cancel safety depends on the HTTP method and endpoint. Dropping the
    /// future stops local response handling and leaves the client usable; a
    /// read can be retried, while a write that has already been sent may
    /// still take effect on Prowlarr (see [`Error::outcome_unknown`]).
    pub async fn bytes(self) -> Result<bytes::Bytes> {
        self.response().await?.bytes()
    }

    async fn response(self) -> Result<Response> {
        let query = self.query?;
        self.client
            .send(self.method, Route::raw(self.segments), &query, self.body)
            .await
    }
}

impl ProwlarrClient {
    /// Starts a request to the path made of `segments`, below the base URL.
    ///
    /// Use it for an endpoint the typed handles do not cover. Each segment is
    /// one path segment, percent-encoded, so `["api", "v1", "tag"]` requests
    /// `api/v1/tag`.
    pub fn request<S>(&self, method: Method, segments: impl IntoIterator<Item = S>) -> Request<'_>
    where
        S: Into<Cow<'static, str>>,
    {
        Request::new(self, method, segments.into_iter().map(Into::into).collect())
    }
}
