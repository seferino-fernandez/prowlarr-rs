//! The seam between building a request and sending it.
//!
//! [`ProwlarrClient`](super::ProwlarrClient) turns every call into a
//! [`PreparedRequest`] and hands it to a [`Transport`], which answers with a
//! [`RawResponse`]. Secret collection, error-body capping and redaction,
//! decoding and tracing all happen on the client's side of the seam, so every
//! transport gets them.

use futures_util::future::BoxFuture;

use crate::error::TimeoutKind;
use crate::{Method, Result};

/// One request, as the client built it and before any transport sends it.
#[cfg_attr(
    not(feature = "test-util"),
    expect(
        unreachable_pub,
        reason = "only the test-util transport hands requests out"
    )
)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PreparedRequest {
    /// The HTTP method.
    pub method: Method,
    /// The route template, such as `/api/v1/indexer/{id}`, or `(raw)` for a
    /// raw request.
    pub route: &'static str,
    /// The percent-encoded path below the base URL, such as
    /// `/api/v1/indexer/7`.
    pub path: String,
    /// The query pairs, in the order they are sent.
    pub query: Vec<(String, String)>,
    /// The body.
    pub body: PreparedBody,
    /// The time limit the request runs under.
    pub timeout: TimeoutKind,
    /// Whether an HTTP 400 carries a result, so its body is read whole.
    pub(crate) result_on_400: bool,
}

/// The body of a [`PreparedRequest`].
#[cfg_attr(
    not(feature = "test-util"),
    expect(
        unreachable_pub,
        reason = "only the test-util transport hands requests out"
    )
)]
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PreparedBody {
    /// No body.
    None,
    /// A JSON body, exactly as it is sent.
    Json(bytes::Bytes),
    /// A backup upload sent as the multipart file part `file`. The upload's
    /// bytes are streamed by the transport and are not kept here.
    Multipart {
        /// The uploaded file's name.
        filename: String,
    },
}

/// A response with its whole body read.
///
/// An HTTP transport stops reading a failed response's body one byte past
/// the error-body cap, so the client can tell that it was cut short. It reads
/// an HTTP 400 whole when [`PreparedRequest::result_on_400`] says so.
pub(crate) struct RawResponse {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: bytes::Bytes,
}

/// Sends a [`PreparedRequest`] and returns its [`RawResponse`].
pub(crate) trait Transport: Send + Sync {
    /// Sends `request`, streaming `upload` as the multipart file part when the
    /// body is [`PreparedBody::Multipart`].
    fn send(
        &self,
        request: PreparedRequest,
        upload: Option<reqwest::Body>,
    ) -> BoxFuture<'_, Result<RawResponse>>;
}
