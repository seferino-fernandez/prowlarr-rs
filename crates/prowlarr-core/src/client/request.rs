//! Sends Prowlarr requests and decodes their responses.
//!
//! [`ProwlarrClient::call`](super::ProwlarrClient) takes a plain request
//! description - a [`Method`], a [`Route`], ordered query pairs and a
//! [`RequestBody`] - and prepares it into a [`PreparedRequest`] that the
//! client's transport sends. It serializes a request body once and collects
//! the request's secrets from that serialized value. [`Response`] carries
//! those secrets, for the text an error writes to logs, and maps status codes
//! and response bodies into the crate's errors and typed success values.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::value::RawValue;
use std::fmt;
use std::time::{Duration, SystemTime};

use super::route::Route;
use super::transport::{PreparedBody, PreparedRequest, RawResponse};
use crate::error::{
    ConfigError, DEFAULT_RETRY_AFTER, DeserializationError, Error, MAX_ERROR_MESSAGE_BYTES,
    TimeoutKind,
};
use crate::models::{
    BackupUpload, Page, PageSize, ProviderTestAllResult, ProviderTestResult,
    ProviderValidationFailure, RecordPage,
};
use crate::redact::{PreparedSecrets, source_secrets};
use crate::{Method, Result, SecretString};

/// One query pair, sent in order after any earlier pairs.
///
/// Values are sent as their text form; numbers and booleans use the same
/// text their form encoding produces, so `7` and `true` go on the wire as
/// `7` and `true`.
pub(super) type QueryPair = (&'static str, String);

/// The body a request sends.
pub(super) enum RequestBody {
    /// The request sends no body.
    None,
    /// A JSON body, serialized once by [`RequestBody::json`].
    Json(JsonBody),
    /// A backup upload, streamed untouched as the multipart part `file`
    /// with its filename and MIME type `application/octet-stream`. Its only
    /// request secret is the API key.
    BackupUpload(BackupUpload),
}

/// A request body serialized to JSON once.
///
/// Only [`RequestBody::json`] builds one, so the value that is sent and the
/// value request secrets are collected from cannot differ.
pub(super) struct JsonBody(serde_json::Result<serde_json::Value>);

impl RequestBody {
    /// Serializes `body` once into the JSON value the request sends.
    pub(super) fn json<B: Serialize + ?Sized>(body: &B) -> Self {
        Self::Json(JsonBody(serde_json::to_value(body)))
    }

    /// Prepares the body for sending and returns the request's secrets: the
    /// API key, plus the secrets a JSON body carries, collected from the
    /// serialized value whose bytes are sent.
    fn prepare(
        self,
        api_key: &SecretString,
    ) -> Result<(PreparedBody, Option<reqwest::Body>, Vec<SecretString>)> {
        match self {
            Self::None => Ok((PreparedBody::None, None, vec![api_key.clone()])),
            Self::BackupUpload(upload) => Ok((
                PreparedBody::Multipart {
                    filename: upload.filename,
                },
                Some(upload.body),
                vec![api_key.clone()],
            )),
            Self::Json(JsonBody(value)) => {
                let value = value.map_err(unserializable_body)?;
                let bytes = serde_json::to_vec(&value).map_err(unserializable_body)?;
                let mut secrets = source_secrets(&value);
                secrets.push(api_key.clone());
                Ok((PreparedBody::Json(bytes.into()), None, secrets))
            }
        }
    }
}

fn unserializable_body(_: serde_json::Error) -> Error {
    Error::InvalidInput {
        field: "body",
        message: "cannot be serialized as JSON".to_string(),
    }
}

/// Maximum upstream error-body bytes retained in a crate error.
const MAX_ERROR_BODY_BYTES: usize = MAX_ERROR_MESSAGE_BYTES;

/// A response carrying its route template and its request secrets.
///
/// Endpoint modules choose one success decoder - JSON, empty, or text -
/// while this type handles authentication, rate limiting, bounded error bodies,
/// request-secret masking, and deserialization context consistently. Every
/// decoder masks the request's secrets in error bodies and deserialization
/// context, and none changes a success value; no endpoint chooses how.
pub(super) struct Response {
    raw: RawResponse,
    route: &'static str,
    /// Searched for only in the text of an error.
    secrets: Vec<SecretString>,
    target: Option<Target>,
}

/// The one identified resource a call targets, named by an HTTP 404.
struct Target {
    kind: &'static str,
    id: String,
}

impl Response {
    /// Marks the call as targeting the resource `kind` with identifier `id`,
    /// so an HTTP 404 becomes [`Error::NotFound`] instead of [`Error::Api`].
    pub(super) fn targeting(mut self, kind: &'static str, id: &dyn fmt::Display) -> Self {
        self.target = Some(Target {
            kind,
            id: id.to_string(),
        });
        self
    }

    /// Decodes a successful response as JSON, without masking any value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Deserialization`] when a successful body is not valid
    /// JSON for `T`. Also returns an authentication, rate-limit, or API error
    /// when the response status cannot be accepted.
    pub(super) fn json<T: DeserializeOwned>(self) -> Result<T> {
        if self.is_success() {
            self.json_body()
        } else {
            Err(self.into_error())
        }
    }

    /// Decodes one page of a successful JSON array, without masking any value.
    ///
    /// `keep` chooses the records the pages are cut from. Only the records on
    /// the page are decoded, so the rest of a large list costs one scan.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Deserialization`] when a successful body is not a JSON
    /// array, or a record on the page is not valid for `T`. Also returns an
    /// authentication, rate-limit, or API error when the response status
    /// cannot be accepted.
    pub(super) fn json_page<T: DeserializeOwned>(
        self,
        page: Page,
        page_size: PageSize,
        keep: impl Fn(&RawValue) -> bool,
    ) -> Result<RecordPage<T>> {
        if !self.is_success() {
            return Err(self.into_error());
        }
        let mut kept: Vec<&RawValue> = serde_json::from_slice(&self.raw.body)
            .map_err(|source| self.deserialization_error(&source, &self.raw.body))?;
        kept.retain(|record| keep(record));
        let records = kept
            .chunks(to_usize(page_size.get()))
            .nth(to_usize(page.get()).saturating_sub(1))
            .unwrap_or_default()
            .iter()
            .map(|record| {
                serde_json::from_str(record.get())
                    .map_err(|source| self.deserialization_error(&source, record.get().as_bytes()))
            })
            .collect::<Result<_>>()?;
        Ok(RecordPage {
            page,
            page_size,
            total_records: kept.len(),
            records,
        })
    }

    /// Returns a successful response body as sent.
    ///
    /// # Errors
    ///
    /// Returns an authentication, rate-limit, or API error when the response
    /// status cannot be accepted.
    pub(super) fn bytes(self) -> Result<bytes::Bytes> {
        if self.is_success() {
            Ok(self.raw.body)
        } else {
            Err(self.into_error())
        }
    }

    /// Accepts a successful response, ignoring its body.
    ///
    /// # Errors
    ///
    /// Returns an authentication, rate-limit, or API error when the response
    /// status cannot be accepted.
    pub(super) fn empty(self) -> Result<()> {
        self.bytes().map(drop)
    }

    /// Decodes a successful response as lossily decoded UTF-8 text.
    ///
    /// The request's secrets are masked in an error body. A successful text
    /// body, such as a log file, is returned as sent.
    ///
    /// # Errors
    ///
    /// Returns an authentication, rate-limit, or API error when the response
    /// status cannot be accepted. Invalid UTF-8 is replaced lossily and does
    /// not produce an error.
    pub(super) fn text(self) -> Result<String> {
        let bytes = self.bytes()?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Decodes a provider test: an HTTP 400 lists what failed.
    pub(super) fn provider_test(self) -> Result<ProviderTestResult> {
        if self.is_success() {
            return Ok(ProviderTestResult::valid());
        }
        if self.is_test_failure() {
            let failures: Vec<ProviderValidationFailure> = self.json_body()?;
            return Ok(ProviderTestResult::invalid(failures));
        }
        Err(self.into_error())
    }

    /// Decodes a test of every provider: an HTTP 400 carries the same list as
    /// a success, with at least one failed test in it.
    pub(super) fn provider_test_all<Id>(self) -> Result<Vec<ProviderTestAllResult<Id>>>
    where
        Id: DeserializeOwned,
    {
        if self.is_success() || self.is_test_failure() {
            return self.json_body();
        }
        Err(self.into_error())
    }

    /// Whether this is an HTTP 400 that carries test results, which are a
    /// list. Prowlarr, or a proxy in front of it, also answers 400 to a
    /// request it cannot use.
    fn is_test_failure(&self) -> bool {
        self.raw.status == BAD_REQUEST && self.raw.body.trim_ascii_start().starts_with(b"[")
    }

    fn json_body<T: DeserializeOwned>(self) -> Result<T> {
        serde_json::from_slice(&self.raw.body)
            .map_err(|source| self.deserialization_error(&source, &self.raw.body))
    }

    /// The error for `source`, raised decoding `part` of the body and
    /// positioned in the whole body.
    fn deserialization_error(&self, source: &serde_json::Error, part: &[u8]) -> Error {
        let body = &self.raw.body;
        let start = part.as_ptr().addr().checked_sub(body.as_ptr().addr());
        let before = start
            .and_then(|start| body.get(..start))
            .unwrap_or_default();
        Error::Deserialization {
            endpoint: self.route,
            source: DeserializationError::from_serde(source, &PreparedSecrets::new(&self.secrets))
                .after(before),
        }
    }

    fn is_success(&self) -> bool {
        (200..300).contains(&self.raw.status)
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.raw
            .headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn into_error(mut self) -> Error {
        let status = self.raw.status;
        match status {
            300..=399 => return Error::Redirected { status },
            401 => return Error::Authentication,
            403 => return Error::Forbidden,
            429 => {
                let retry_after = self
                    .header("retry-after")
                    .and_then(|value| parse_retry_after(value, SystemTime::now()))
                    .unwrap_or(DEFAULT_RETRY_AFTER);
                return Error::RateLimited { retry_after };
            }
            _ => {}
        }
        if status == 404
            && let Some(Target { kind, id }) = self.target.take()
        {
            return Error::NotFound { kind, id };
        }
        if self.raw.body.len() > MAX_ERROR_BODY_BYTES {
            return Error::api(
                status,
                "upstream error response exceeded the 8192-byte limit",
            );
        }
        Error::api_with_secrets(
            status,
            &String::from_utf8_lossy(&self.raw.body),
            &PreparedSecrets::new(&self.secrets),
        )
    }
}

const BAD_REQUEST: u16 = 400;

/// `value`, a positive page number or size, as a count of records.
fn to_usize(value: i32) -> usize {
    usize::try_from(value).unwrap_or(usize::MAX)
}

fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(Duration::from_secs(seconds));
    }
    let timestamp: u64 = jiff::fmt::rfc2822::DateTimeParser::new()
        .parse_timestamp(value)
        .ok()?
        .as_second()
        .try_into()
        .ok()?;
    let deadline = SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(timestamp))?;
    Some(Duration::from_secs(
        deadline.duration_since(now).unwrap_or_default().as_secs(),
    ))
}

impl super::ProwlarrClient {
    /// Sends one request to `route` and returns its response.
    ///
    /// `query` is sent in order, repeated keys included; an empty list sends
    /// no query string. `body` is the only way to send a body, so the
    /// request's secrets always come from the body that is sent, plus the API
    /// key.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any I/O when a path segment is
    /// empty, `.` or `..`, or holds a tab or line break.
    pub(super) async fn call(
        &self,
        method: Method,
        route: Route<'_>,
        query: &[QueryPair],
        body: RequestBody,
    ) -> Result<Response> {
        self.send(method, route, query, body).await
    }

    /// Sends one request like [`Self::call`], with query keys that need not
    /// be static.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before any I/O when a path segment is
    /// empty, `.` or `..`, or holds a tab or line break.
    #[tracing::instrument(
        name = "call",
        level = "debug",
        skip_all,
        fields(method = %method, route = route.template)
    )]
    pub(super) async fn send<K, V>(
        &self,
        method: Method,
        route: Route<'_>,
        query: &[(K, V)],
        body: RequestBody,
    ) -> Result<Response>
    where
        K: AsRef<str> + Sync,
        V: AsRef<str> + Sync,
    {
        let (request, upload, secrets) = self.prepare(method, &route, query, body)?;
        let started = std::time::Instant::now();
        let result = self.inner.transport.send(request, upload).await;
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        match result {
            Ok(raw) => {
                tracing::debug!(status = raw.status, elapsed_ms, "request completed");
                Ok(Response {
                    raw,
                    route: route.template,
                    secrets,
                    target: None,
                })
            }
            Err(error) => {
                tracing::debug!(elapsed_ms, error = %error.public_message(), "request failed");
                Err(error)
            }
        }
    }

    /// Builds the request a call sends, without sending it, and collects the
    /// request's secrets.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] when a path segment is empty, `.` or
    /// `..`, or holds a tab or line break, and when a JSON body cannot be
    /// serialized.
    fn prepare<K, V>(
        &self,
        method: Method,
        route: &Route<'_>,
        query: &[(K, V)],
        body: RequestBody,
    ) -> Result<(PreparedRequest, Option<reqwest::Body>, Vec<SecretString>)>
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut url = self.inner.base_url.clone();
        url.set_query(None);
        url.path_segments_mut()
            .map_err(|()| Error::Config(ConfigError::BaseUrlNotHttp))?
            .clear()
            .extend(route.segments()?);
        let (body, upload, secrets) = body.prepare(&self.inner.api_key)?;
        let request = PreparedRequest {
            method,
            route: route.template,
            path: url.path().to_owned(),
            query: query
                .iter()
                .map(|(key, value)| (key.as_ref().to_owned(), value.as_ref().to_owned()))
                .collect(),
            body,
            timeout: if route.transfer {
                TimeoutKind::Transfer
            } else {
                TimeoutKind::Request
            },
            result_on_400: route.result_on_400,
        };
        Ok((request, upload, secrets))
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::parse_retry_after;

    #[test]
    fn retry_after_accepts_http_date() {
        let base = jiff::fmt::rfc2822::DateTimeParser::new()
            .parse_timestamp("Wed, 15 Jul 2026 12:00:00 GMT")
            .unwrap()
            .as_second();
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(base.try_into().unwrap());

        assert_eq!(
            parse_retry_after("Wed, 15 Jul 2026 12:00:17 GMT", now),
            Some(Duration::from_secs(17))
        );
    }
}
