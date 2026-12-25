//! Defines failures returned through the crate-level [`Result`].

use std::borrow::Cow;
use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::error::Category;
use thiserror::Error;

use crate::models::CommandId;
use crate::redact::{MASKED_VALUE, PreparedSecrets};

/// Retry delay used when an HTTP 429 omits or malforms `Retry-After`.
pub(crate) const DEFAULT_RETRY_AFTER: Duration = Duration::from_secs(60);
/// Maximum UTF-8 bytes retained in the final upstream error message.
pub(crate) const MAX_ERROR_MESSAGE_BYTES: usize = 8 * 1024;
/// Message used when a data error's text cannot be shown without body values.
const UNMATCHED_DATA_MESSAGE: &str =
    "response contained data that does not match the expected type";
/// Public message for a response Prowlarr sent but the caller cannot use.
const UNEXPECTED_RESPONSE_MESSAGE: &str = "Prowlarr returned an unexpected response";

/// Represents a `prowlarr-core` operation that can return [`Error`](enum@Error).
pub type Result<T> = std::result::Result<T, Error>;

/// Describes input, configuration, transport, and Prowlarr response failures.
///
/// A variant either shows its inner error in its message or returns it from
/// [`std::error::Error::source`], never both, so a chain printer such as
/// anyhow's `{:#}` prints each cause once.
///
/// The enum is non-exhaustive so callers should include a fallback match arm.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    /// A caller supplied a value that cannot be represented by an endpoint.
    #[error("invalid input for {field}: {message}")]
    InvalidInput {
        /// Name of the invalid field.
        field: &'static str,
        /// Actionable validation message.
        message: String,
    },

    /// A command was queued, but a subsequent status read failed.
    #[error("command {id} is already queued, but reading its status failed")]
    CommandQueued {
        /// Identifier of the command that remains queued or running.
        id: CommandId,
        /// Failure returned by the status read.
        #[source]
        source: Box<Error>,
    },

    /// The HTTP transport failed while connecting, sending, or reading a body.
    ///
    /// URLs are removed from the wrapped error to avoid exposing credentials
    /// carried in query parameters.
    #[error("HTTP transport error")]
    Http(#[source] reqwest::Error),

    /// Prowlarr did not answer within a configured time limit.
    #[error("Prowlarr did not answer within the {kind} timeout")]
    Timeout {
        /// The limit that elapsed.
        kind: TimeoutKind,
    },

    /// Prowlarr returned a non-success status that no other variant describes.
    #[error("{0}")]
    Api(ApiError),

    /// Prowlarr answered with a 3xx status, which the client never follows.
    ///
    /// The `Location` target is left out because it can carry credentials.
    #[error("Prowlarr answered with a redirect (HTTP {status}); check the base URL")]
    Redirected {
        /// HTTP status of the redirect response.
        status: u16,
    },

    /// Prowlarr rejected the configured API key with HTTP 401.
    #[error(
        "authentication failed; check PROWLARR_API_KEY, PROWLARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    Authentication,

    /// Prowlarr, or a proxy in front of it, refused the request with HTTP 403.
    #[error(
        "Prowlarr refused the request (HTTP 403); check the API key's permissions and any \
         reverse-proxy rules"
    )]
    Forbidden,

    /// Prowlarr returned HTTP 404 for a call that targets one identified
    /// resource.
    ///
    /// A 404 from any other route stays an [`Error::Api`];
    /// [`Error::is_not_found`] is true for both.
    #[error("{kind} {id} was not found")]
    NotFound {
        /// Human-readable resource name, such as `indexer` or `task`.
        kind: &'static str,
        /// Identifier the call targeted.
        id: String,
    },

    /// Prowlarr returned HTTP 429 and asked the caller to delay retrying.
    #[error("rate limited; retry after {}s", .retry_after.as_secs())]
    RateLimited {
        /// Delay to wait before retrying.
        retry_after: Duration,
    },

    /// A successful response did not match the endpoint's documented JSON shape.
    #[error("failed to deserialize response from {endpoint}")]
    Deserialization {
        /// Template of the route the response came from, such as
        /// `/api/v1/indexer/{id}`; identifiers are never filled in.
        endpoint: &'static str,
        /// Redacted JSON decoder error that keeps the expected type and position.
        #[source]
        source: DeserializationError,
    },

    /// Configuration contains an invalid or conflicting value.
    #[error("configuration error: {0}")]
    Config(ConfigError),

    /// A local file operation failed.
    ///
    /// The client reports its own unreadable files as [`ConfigError`]; this is
    /// for a caller that returns this error type from its own file operations.
    #[error("I/O error")]
    Io(#[from] std::io::Error),

    /// No API key was provided by configuration, environment, or caller override.
    #[error(
        "no API key configured; set PROWLARR_API_KEY, PROWLARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml"
    )]
    MissingApiKey,
}

/// Names the time limit an [`Error::Timeout`] exceeded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TimeoutKind {
    /// Establishing the connection took longer than the connect limit.
    Connect,
    /// The whole request took longer than the request limit.
    Request,
    /// A streamed transfer took longer than the transfer limit.
    Transfer,
}

impl fmt::Display for TimeoutKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Connect => "connect",
            Self::Request => "request",
            Self::Transfer => "transfer",
        })
    }
}

impl From<reqwest::Error> for Error {
    fn from(source: reqwest::Error) -> Self {
        Self::transport(source, TimeoutKind::Request)
    }
}

impl Error {
    /// Maps a transport failure of a request that ran under the `applied`
    /// time limit: a connect timeout stays [`TimeoutKind::Connect`], and any
    /// other timeout is `applied`.
    pub(crate) fn transport(source: reqwest::Error, applied: TimeoutKind) -> Self {
        if source.is_timeout() {
            let kind = if source.is_connect() {
                TimeoutKind::Connect
            } else {
                applied
            };
            return Self::Timeout { kind };
        }
        Self::Http(source.without_url())
    }
}

const _: () = {
    const fn assert<T: Send + Sync + 'static>() {}
    assert::<Error>();
    assert::<ApiError>();
    assert::<ConfigError>();
};

impl Error {
    /// Builds an [`Error::Api`] from an HTTP status and a raw response body.
    ///
    /// The message is taken from the body's `message`, `detail`,
    /// `error.message`, or every validation failure when the body is JSON,
    /// and from the trimmed body otherwise, bounded to 8 KiB. A masked copy
    /// serves the `Display` and `Debug` output.
    pub(crate) fn api(status: u16, body: &str) -> Self {
        Self::api_with_secrets(
            status,
            body,
            &PreparedSecrets::new(&[] as &[crate::SecretString]),
        )
    }

    /// The error for a success answer that lacks what the call needs from it.
    ///
    /// `problem` is this crate's own text.
    pub(crate) fn unusable_answer(problem: &str) -> Self {
        Self::api(200, problem)
    }

    /// Builds an [`Error::Api`] like [`Self::api`], also masking every exact
    /// representation of `secrets` in its `Display` and `Debug` output.
    pub(crate) fn api_with_secrets(status: u16, body: &str, secrets: &PreparedSecrets) -> Self {
        let body = match body.trim() {
            "" => "upstream returned an empty error response",
            body => body,
        };
        let (message, masked) = if let Ok(mut json) =
            serde_json::from_str::<serde_json::Value>(body)
        {
            let message = json_message(&json, |field, text| format!("{field}: {text}"))
                .unwrap_or_else(|| body.to_string());
            secrets.redact_json(&mut json);
            let masked = json_message(&json, |field, text| masked_failure(field, text, secrets))
                .unwrap_or_else(|| json.to_string());
            (message, secrets.mask(&masked, false).into_owned())
        } else {
            (body.to_string(), secrets.mask(body, true).into_owned())
        };
        Self::Api(ApiError {
            status,
            message: bound_message(message),
            masked: bound_message(masked),
        })
    }

    /// Reports whether Prowlarr returned HTTP 404, as [`Error::NotFound`]
    /// or as an [`Error::Api`] with status 404.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::Error;
    ///
    /// let error = Error::NotFound { kind: "indexer", id: "7".to_string() };
    /// assert!(error.is_not_found());
    /// assert!(!Error::Authentication.is_not_found());
    /// ```
    #[must_use]
    pub const fn is_not_found(&self) -> bool {
        matches!(self, Self::NotFound { .. }) || matches!(self, Self::Api(api) if api.status == 404)
    }

    /// Reports whether Prowlarr may have acted on the request even though the
    /// call failed.
    ///
    /// True when the request may have reached Prowlarr but its answer was
    /// lost or unusable: a request or transfer timeout, a transport failure
    /// after the connection was made, a success answer the caller cannot use,
    /// an HTTP 502 or 504 from a proxy that lost Prowlarr's answer, or a
    /// queued command whose status read failed. Check state before retrying
    /// a non-idempotent call that failed this way.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::Error;
    /// use prowlarr_core::error::TimeoutKind;
    ///
    /// assert!(Error::Timeout { kind: TimeoutKind::Request }.outcome_unknown());
    /// assert!(!Error::Timeout { kind: TimeoutKind::Connect }.outcome_unknown());
    /// assert!(!Error::Authentication.outcome_unknown());
    /// ```
    #[must_use]
    pub fn outcome_unknown(&self) -> bool {
        match self {
            Self::Timeout { kind } => match kind {
                TimeoutKind::Connect => false,
                TimeoutKind::Request | TimeoutKind::Transfer => true,
            },
            Self::Deserialization { .. } | Self::CommandQueued { .. } => true,
            Self::Http(error) => !error.is_connect() && !error.is_builder(),
            Self::Api(api) => matches!(api.status, 200..=299 | 502 | 504),
            Self::InvalidInput { .. }
            | Self::Redirected { .. }
            | Self::Authentication
            | Self::Forbidden
            | Self::NotFound { .. }
            | Self::RateLimited { .. }
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey => false,
        }
    }

    /// Returns what Prowlarr, or a proxy in front of it, said about the failed
    /// request: the [`ApiError::message`] of an [`Error::Api`] whose status is
    /// not a success.
    ///
    /// It can quote a credential from the request: show it to whoever made the
    /// request, but don't log it. [`Error::public_message`] leaves it out.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::Error;
    ///
    /// assert_eq!(Error::Authentication.rejection_reason(), None);
    /// ```
    #[must_use]
    pub fn rejection_reason(&self) -> Option<&str> {
        match self {
            Self::Api(api) if !(200..300).contains(&api.status) => Some(api.message()),
            Self::Api(_)
            | Self::InvalidInput { .. }
            | Self::CommandQueued { .. }
            | Self::Http(_)
            | Self::Timeout { .. }
            | Self::Redirected { .. }
            | Self::Authentication
            | Self::Forbidden
            | Self::NotFound { .. }
            | Self::RateLimited { .. }
            | Self::Deserialization { .. }
            | Self::Config(_)
            | Self::Io(_)
            | Self::MissingApiKey => None,
        }
    }

    /// Returns a message that is safe to show to a CLI user or an MCP client.
    ///
    /// The message never contains a URL or a response body. Upstream API
    /// errors expose only their status; a 2xx [`Error::Api`] and
    /// [`Error::Deserialization`] both mean Prowlarr sent a response the
    /// caller cannot use. Transport failures name their cause, such as a
    /// refused connection or a failed TLS handshake, and I/O failures name
    /// their cause. Every other variant keeps its [`Display`](fmt::Display)
    /// text.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::Error;
    ///
    /// assert_eq!(
    ///     Error::NotFound { kind: "indexer", id: "7".to_string() }.public_message(),
    ///     "indexer 7 was not found"
    /// );
    /// ```
    #[must_use]
    pub fn public_message(&self) -> Cow<'_, str> {
        match self {
            Self::Api(api) if (200..300).contains(&api.status) => {
                Cow::Borrowed(UNEXPECTED_RESPONSE_MESSAGE)
            }
            Self::Deserialization { .. } => Cow::Borrowed(UNEXPECTED_RESPONSE_MESSAGE),
            Self::Api(api) => Cow::Owned(format!(
                "Prowlarr API request failed with status {}",
                api.status
            )),
            Self::CommandQueued { id, source } => Cow::Owned(format!(
                "{}; command {id} is already queued",
                source.public_message()
            )),
            Self::Http(error) if error.is_builder() => {
                Cow::Borrowed("the request could not be built")
            }
            Self::Http(error) => match transport_cause(error) {
                TransportCause::Request => Cow::Borrowed("lost the connection to Prowlarr"),
                cause @ (TransportCause::ConnectionRefused
                | TransportCause::DnsLookup
                | TransportCause::TlsHandshake
                | TransportCause::Connect) => Cow::Owned(format!("cannot reach Prowlarr: {cause}")),
            },
            Self::Io(source) => Cow::Owned(format!("I/O error: {source}")),
            Self::InvalidInput { .. }
            | Self::Timeout { .. }
            | Self::Authentication
            | Self::Forbidden
            | Self::NotFound { .. }
            | Self::RateLimited { .. }
            | Self::Redirected { .. }
            | Self::Config(_)
            | Self::MissingApiKey => Cow::Owned(self.to_string()),
        }
    }
}

/// The kind of transport failure [`Error::public_message`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TransportCause {
    ConnectionRefused,
    DnsLookup,
    TlsHandshake,
    Connect,
    Request,
}

impl fmt::Display for TransportCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ConnectionRefused => "connection refused",
            Self::DnsLookup => "DNS lookup failed",
            Self::TlsHandshake => "TLS handshake failed",
            Self::Connect => "could not connect",
            Self::Request => "request failed",
        })
    }
}

/// Classifies a transport failure by walking its source chain.
///
/// An `io::Error`'s `source` skips the error it wraps, which is where the
/// TLS stack puts its error, so the walk steps into the wrapped error instead.
pub(crate) fn transport_cause(error: &(dyn std::error::Error + 'static)) -> TransportCause {
    let mut dns = false;
    let mut tls = false;
    let mut connect = false;
    let mut next = Some(error);
    while let Some(current) = next {
        next = current.source();
        if let Some(io) = current.downcast_ref::<std::io::Error>() {
            if io.kind() == std::io::ErrorKind::ConnectionRefused {
                return TransportCause::ConnectionRefused;
            }
            if let Some(inner) = io.get_ref() {
                next = Some(inner);
            }
        }
        if let Some(reqwest) = current.downcast_ref::<reqwest::Error>() {
            connect |= reqwest.is_connect();
        }
        tls |= current.is::<rustls::Error>();
        let text = current.to_string();
        dns |= text.contains("dns error") || text.contains("failed to lookup address");
    }
    if dns {
        TransportCause::DnsLookup
    } else if tls {
        TransportCause::TlsHandshake
    } else if connect {
        TransportCause::Connect
    } else {
        TransportCause::Request
    }
}

/// Describes a non-success Prowlarr response that no other [`enum@Error`] variant
/// describes.
///
/// Only the client builds one. [`ApiError::message`] is what Prowlarr sent;
/// the `Display` and `Debug` output, which ends up in logs, masks the
/// credentials in it.
#[derive(Clone)]
pub struct ApiError {
    status: u16,
    message: String,
    /// `message` with its credentials masked.
    masked: String,
}

impl ApiError {
    /// Returns the HTTP status code: 200 for a success answer that lacks what
    /// the call needs from it.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// Returns Prowlarr's message as it was sent, bounded to 8 KiB.
    ///
    /// It can quote a credential from the request, so don't log it: log the
    /// error itself, which masks credentials.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// What the `Display` and `Debug` output says in place of the message.
    #[cfg(test)]
    pub(crate) fn logged(&self) -> &str {
        &self.masked
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "API error ({}): {}", self.status, self.masked)
    }
}

impl fmt::Debug for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiError")
            .field("status", &self.status)
            .field("message", &self.masked)
            .finish()
    }
}

/// Describes an invalid or conflicting configuration value.
///
/// # Examples
///
/// ```
/// use prowlarr_core::error::ConfigError;
///
/// assert_eq!(
///     ConfigError::ApiKeySourceConflict.to_string(),
///     "set either api_key or api_key_file, not both"
/// );
/// ```
#[derive(Debug, Clone, Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The configuration file sets both `api_key` and `api_key_file`.
    #[error("set either api_key or api_key_file, not both")]
    ApiKeySourceConflict,

    /// The file named by a path argument or `PROWLARR_CONFIG` does not exist.
    #[error("config file not found: {}", .0.display())]
    FileNotFound(PathBuf),

    /// The configuration file exists but cannot be read.
    #[error("cannot read config file {}: {kind}", .path.display())]
    FileUnreadable {
        /// Path of the configuration file.
        path: PathBuf,
        /// Kind of the read failure.
        kind: std::io::ErrorKind,
    },

    /// The configuration file is not valid TOML for the expected shape.
    ///
    /// The message never quotes the offending line or value, because a
    /// config line can hold the API key.
    #[error("invalid config file {}: {}", .path.display(), Located::new(*.line, *.column, .message))]
    Parse {
        /// Path of the file that failed to parse.
        path: PathBuf,
        /// One-based line of the error, or zero when unknown.
        line: usize,
        /// One-based column of the error, or zero when unknown.
        column: usize,
        /// Parser message with the values it quotes masked.
        message: String,
    },

    /// An environment variable is set to a value that does not have the
    /// expected form.
    ///
    /// The message names the variable and the expected form but never the
    /// value, because a value such as a base URL can carry credentials.
    #[error("invalid {var}: expected {expected}")]
    InvalidEnv {
        /// Name of the environment variable.
        var: String,
        /// Description of the accepted values.
        expected: &'static str,
    },

    /// The environment variable that sets the base URL holds an unusable one.
    ///
    /// The message gives the reason but never the value, because a URL can
    /// carry credentials.
    #[error("invalid {var}: {reason}")]
    InvalidEnvBaseUrl {
        /// Name of the environment variable.
        var: &'static str,
        /// Why the value was refused.
        reason: Box<Self>,
    },

    /// The base URL cannot be parsed.
    #[error("invalid base URL: {0}")]
    InvalidBaseUrl(url::ParseError),

    /// The base URL is not an HTTP(S) URL that can host API routes.
    #[error("base URL must be an HTTP(S) URL that can host API routes")]
    BaseUrlNotHttp,

    /// The base URL carries a username or password.
    #[error("base URL must not contain username or password userinfo")]
    BaseUrlHasUserInfo,

    /// The API key is empty or only whitespace.
    #[error("API key must not be empty")]
    EmptyApiKey,

    /// The secret file that supplies the API key cannot be read.
    ///
    /// The message names the setting and the path but never the file's
    /// content.
    #[error("cannot read {var} file {}: {kind}", .path.display())]
    SecretFile {
        /// Setting that named the file: `PROWLARR_API_KEY_FILE` or
        /// `api_key_file`.
        var: &'static str,
        /// Path of the secret file.
        path: PathBuf,
        /// Kind of the read failure.
        kind: std::io::ErrorKind,
    },

    /// The API key holds characters that an HTTP header cannot carry.
    #[error("API key contains characters not allowed in an HTTP header")]
    InvalidApiKey,
}

/// Formats a parse message as `line {line}, column {column}: {message}`, or the
/// message alone when the line is zero (unknown).
pub(crate) struct Located<'a> {
    line: usize,
    column: usize,
    message: &'a str,
}

impl<'a> Located<'a> {
    pub(crate) const fn new(line: usize, column: usize, message: &'a str) -> Self {
        Self {
            line,
            column,
            message,
        }
    }
}

impl fmt::Display for Located<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}, column {}: ", self.line, self.column)?;
        }
        f.write_str(self.message)
    }
}

/// Describes why a response body could not be decoded as JSON.
///
/// The message never contains values from the response body: data errors keep
/// what was expected and the kind of value found, while body strings, numbers,
/// variant names, field names, and custom decoder messages are removed.
///
/// # Examples
///
/// ```
/// use prowlarr_core::error::DeserializationError;
///
/// let source = serde_json::from_str::<Vec<String>>(r#""hunter2""#).unwrap_err();
/// let error = DeserializationError::from(source);
/// assert_eq!(
///     error.to_string(),
///     "invalid type: string, expected a sequence at line 1 column 9"
/// );
/// assert!(!format!("{error:?}").contains("hunter2"));
/// ```
#[derive(Debug, Clone)]
pub struct DeserializationError {
    message: String,
    line: usize,
    column: usize,
}

impl DeserializationError {
    pub(crate) fn from_serde(error: &serde_json::Error, secrets: &PreparedSecrets) -> Self {
        Self {
            message: secrets
                .mask(&redact_serde_message(error), false)
                .into_owned(),
            line: error.line(),
            column: error.column(),
        }
    }

    /// Moves the position past `before`, the text ahead of the decoded part.
    pub(crate) fn after(mut self, before: &[u8]) -> Self {
        let mut lines = before.split(|byte| *byte == b'\n');
        let same_line = lines.next_back().unwrap_or_default();
        if self.line == 1 {
            self.column = self.column.saturating_add(same_line.len());
        }
        if self.line > 0 {
            self.line = self.line.saturating_add(lines.count());
        }
        self
    }

    /// Returns the one-based line where decoding failed, or zero when unknown.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.line
    }

    /// Returns the column where decoding failed, or zero when unknown.
    #[must_use]
    pub const fn column(&self) -> usize {
        self.column
    }
}

impl From<serde_json::Error> for DeserializationError {
    fn from(error: serde_json::Error) -> Self {
        Self::from_serde(&error, &PreparedSecrets::new(&[] as &[crate::SecretString]))
    }
}

impl fmt::Display for DeserializationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)?;
        if self.line > 0 {
            write!(f, " at line {} column {}", self.line, self.column)?;
        }
        Ok(())
    }
}

impl std::error::Error for DeserializationError {}

fn redact_serde_message(error: &serde_json::Error) -> String {
    let full = error.to_string();
    let position = format!(" at line {} column {}", error.line(), error.column());
    let message = full.strip_suffix(&position).unwrap_or(&full);
    match error.classify() {
        Category::Io | Category::Syntax | Category::Eof => message.to_string(),
        Category::Data => {
            redact_data_message(message).unwrap_or_else(|| UNMATCHED_DATA_MESSAGE.to_string())
        }
    }
}

/// Rewrites serde's standard data-error texts, returning `None` for any other text.
fn redact_data_message(message: &str) -> Option<String> {
    for prefix in ["invalid type: ", "invalid value: "] {
        if let Some(rest) = message.strip_prefix(prefix) {
            let (unexpected, expected) = rest.rsplit_once(", expected ")?;
            let kind = unexpected
                .split(['"', '`'])
                .next()
                .unwrap_or_default()
                .trim();
            return Some(format!("{prefix}{kind}, expected {expected}"));
        }
    }
    for (prefix, empty) in [
        ("unknown variant ", ", there are no variants"),
        ("unknown field ", ", there are no fields"),
    ] {
        if message.starts_with(prefix) {
            // Check the empty case first: with no candidates, any `, expected `
            // in the message is part of the name taken from the body.
            if message.ends_with(empty) {
                return Some(format!("{prefix}{MASKED_VALUE}{empty}"));
            }
            let (_, expected) = message.rsplit_once(", expected ")?;
            return Some(format!("{prefix}{MASKED_VALUE}, expected {expected}"));
        }
    }
    ["missing field ", "duplicate field ", "invalid length "]
        .iter()
        .any(|prefix| message.starts_with(prefix))
        .then(|| message.to_string())
}

fn bound_message(mut message: String) -> String {
    if message.len() <= MAX_ERROR_MESSAGE_BYTES {
        return message;
    }
    let mut end = MAX_ERROR_MESSAGE_BYTES;
    while !message.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    message.truncate(end);
    message
}

/// Reads the message of a JSON error body, or returns `None` when it has none.
///
/// `failure` writes one validation failure from its field and message.
fn json_message(
    value: &serde_json::Value,
    failure: impl Fn(&str, &str) -> String,
) -> Option<String> {
    value
        .get("message")
        .or_else(|| value.get("detail"))
        .and_then(serde_json::Value::as_str)
        .or_else(|| value.get("error")?.get("message")?.as_str())
        .map(str::to_string)
        .or_else(|| validation_message(value, failure))
}

/// Joins every validation failure in a JSON error body. Returns `None` when it
/// lists none, or has one this cannot read, so that nothing is left out.
fn validation_message(
    value: &serde_json::Value,
    failure: impl Fn(&str, &str) -> String,
) -> Option<String> {
    let errors = value.get("errors").unwrap_or(value);
    let failures: Vec<String> = if let Some(entries) = errors.as_array() {
        entries
            .iter()
            .map(|entry| listed_failure(entry, &failure))
            .collect::<Option<_>>()?
    } else {
        errors
            .as_object()?
            .iter()
            .flat_map(|(field, messages)| {
                messages
                    .as_array()
                    .map_or(std::slice::from_ref(messages), Vec::as_slice)
                    .iter()
                    .map(move |message| (field, message))
            })
            .map(|(field, message)| Some(failure(field, message.as_str()?)))
            .collect::<Option<_>>()?
    };
    (!failures.is_empty()).then(|| failures.join("; "))
}

/// Reads one `{"propertyName": ..., "errorMessage": ...}` entry.
fn listed_failure(
    entry: &serde_json::Value,
    failure: impl Fn(&str, &str) -> String,
) -> Option<String> {
    let message = entry
        .get("errorMessage")
        .or_else(|| entry.get("message"))?
        .as_str()?;
    let field = entry
        .get("propertyName")
        .and_then(serde_json::Value::as_str)
        .filter(|field| !field.is_empty());
    Some(field.map_or_else(|| message.to_string(), |field| failure(field, message)))
}

/// Writes one validation failure with its credentials masked.
///
/// A lone word after `Password:` may be the value itself. Anything longer is
/// a sentence, whose first word the free-text rules would mask.
fn masked_failure(field: &str, message: &str, secrets: &PreparedSecrets) -> String {
    let failure = format!("{field}: {message}");
    if message.trim().contains(char::is_whitespace) {
        failure
    } else {
        secrets.mask(&failure, true).into_owned()
    }
}

#[cfg(test)]
mod tests {
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer};
    use serde_json::json;

    use std::error::Error as _;
    use std::io;
    use std::time::Duration;

    use super::{
        ConfigError, DeserializationError, Error, TimeoutKind, TransportCause, transport_cause,
    };
    use crate::SecretString;
    use crate::models::CommandId;
    use crate::redact::PreparedSecrets;

    const SENTINEL: &str = "sentinel-body-value";

    #[derive(Debug, Deserialize)]
    enum Kind {
        Alpha,
    }

    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Strict {
        #[expect(dead_code, reason = "decoded only to provoke an unknown-field error")]
        name: String,
    }

    #[derive(Debug, Deserialize)]
    struct Custom {
        #[expect(dead_code, reason = "decoded only to provoke a custom error")]
        #[serde(deserialize_with = "reject_value")]
        value: String,
    }

    fn reject_value<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
        let value = String::deserialize(deserializer)?;
        Err(D::Error::custom(format!("bad {value}")))
    }

    fn decode_error<T: for<'de> Deserialize<'de> + std::fmt::Debug>(
        json: &str,
    ) -> DeserializationError {
        serde_json::from_str::<T>(json)
            .expect_err("test JSON must fail to decode")
            .into()
    }

    fn assert_redacted(error: &DeserializationError, expected: &str) {
        let display = error.to_string();
        let debug = format!("{error:?}");
        assert_eq!(display, expected);
        assert!(!display.contains(SENTINEL), "Display leaked: {display}");
        assert!(!debug.contains(SENTINEL), "Debug leaked: {debug}");
    }

    #[test]
    fn command_queued_keeps_the_status_error_as_its_source() {
        use std::error::Error as _;

        let error = Error::CommandQueued {
            id: CommandId::new(42).expect("positive id"),
            source: Box::new(Error::api(500, "SENTINEL")),
        };
        assert_eq!(
            error.to_string(),
            "command 42 is already queued, but reading its status failed"
        );
        assert!(matches!(
            error
                .source()
                .and_then(|source| source.downcast_ref::<Box<Error>>())
                .map(Box::as_ref),
            Some(Error::Api(api)) if api.status() == 500
        ));
        assert_eq!(
            error.source().map(ToString::to_string).as_deref(),
            Some("API error (500): SENTINEL")
        );
    }

    #[test]
    fn string_for_sequence_keeps_kind_and_expectation() {
        let error = decode_error::<Vec<String>>(&format!(r#""{SENTINEL}""#));
        assert_redacted(
            &error,
            "invalid type: string, expected a sequence at line 1 column 21",
        );
        assert_eq!((error.line(), error.column()), (1, 21));
    }

    #[test]
    fn string_for_integer_keeps_kind_and_expectation() {
        let error = decode_error::<u32>(&format!(r#""{SENTINEL}""#));
        assert_redacted(
            &error,
            "invalid type: string, expected u32 at line 1 column 21",
        );
    }

    #[test]
    fn unknown_variant_redacts_the_variant_name() {
        let error = decode_error::<Kind>(&format!(r#""{SENTINEL}""#));
        assert_redacted(
            &error,
            "unknown variant ********, expected `Alpha` at line 1 column 21",
        );
    }

    #[test]
    fn unknown_field_redacts_the_field_name() {
        let error = decode_error::<Strict>(&format!(r#"{{"{SENTINEL}":1}}"#));
        assert_redacted(
            &error,
            "unknown field ********, expected `name` at line 1 column 22",
        );
    }

    #[test]
    fn unknown_field_without_candidates_ignores_expected_text_in_the_name() {
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct NoFields {}

        let error = decode_error::<NoFields>(&format!(r#"{{"x, expected {SENTINEL}":1}}"#));
        assert_redacted(
            &error,
            "unknown field ********, there are no fields at line 1 column 34",
        );
    }

    #[test]
    fn custom_message_fails_closed() {
        let error = decode_error::<Custom>(&format!(r#"{{"value":"{SENTINEL}"}}"#));
        assert_redacted(
            &error,
            "response contained data that does not match the expected type at line 1 column 31",
        );
    }

    #[test]
    fn syntax_error_keeps_serde_text() {
        let error = decode_error::<Vec<u8>>("[1 x]");
        assert_redacted(&error, "expected `,` or `]` at line 1 column 4");
    }

    #[test]
    fn a_position_moves_past_the_text_before_the_decoded_part() {
        let moved = |line, column, before: &str| {
            let error = DeserializationError {
                message: String::new(),
                line,
                column,
            };
            let moved = error.after(before.as_bytes());
            (moved.line(), moved.column())
        };

        assert_eq!(moved(1, 4, ""), (1, 4));
        assert_eq!(moved(1, 4, "[{},"), (1, 8));
        assert_eq!(moved(1, 4, "[\n{},\n  "), (3, 6));
        // Only the first line of the part shares a line with the text before.
        assert_eq!(moved(2, 4, "[\n{},\n  "), (4, 4));
        // An unknown position stays unknown.
        assert_eq!(moved(0, 0, "[\n{},\n  "), (0, 0));
    }

    #[test]
    fn configured_secrets_are_scrubbed_from_kept_text() {
        let source = serde_json::from_str::<(u8, u8)>("[1]").expect_err("tuple is too short");
        let error = DeserializationError::from_serde(
            &source,
            &PreparedSecrets::new(&[SecretString::from("tuple of size")]),
        );
        assert_eq!(
            error.to_string(),
            "invalid length 1, expected a ******** 2 at line 1 column 3"
        );
    }

    #[test]
    fn an_api_message_is_exact_and_only_the_logged_text_is_masked() {
        let plain = "Password: hunter2 refused at http://h/?apikey=OTHER";
        for (body, expected) in [
            (plain.to_string(), plain),
            (json!({"message": plain}).to_string(), plain),
            (json!({"detail": plain}).to_string(), plain),
            (json!({"error": {"message": plain}}).to_string(), plain),
            (
                json!({"errors": {"Password": ["hunter2"]}}).to_string(),
                "Password: hunter2",
            ),
            (
                json!([{"propertyName": "Password", "errorMessage": "hunter2"}]).to_string(),
                "Password: hunter2",
            ),
            (
                r#"{ "password": "hunter2", "count": 1e3 }"#.to_string(),
                r#"{ "password": "hunter2", "count": 1e3 }"#,
            ),
        ] {
            let secrets = PreparedSecrets::new(&[SecretString::from("hunter2")]);
            let Error::Api(api) = Error::api_with_secrets(400, &body, &secrets) else {
                panic!("expected API error");
            };
            assert_eq!(api.message(), expected);
            for logged in [api.to_string(), format!("{api:?}")] {
                assert!(logged.contains("********"), "{logged}");
                assert!(!logged.contains("hunter2"), "{logged}");
                assert!(!logged.contains("OTHER"), "{logged}");
            }
        }
    }

    #[test]
    fn api_404_and_not_found_are_both_not_found() {
        assert!(Error::api(404, r#"{"message":"indexer not found"}"#).is_not_found());
        assert!(
            Error::NotFound {
                kind: "indexer",
                id: "7".to_string()
            }
            .is_not_found()
        );
        assert!(!Error::api(500, "").is_not_found());
        assert!(!Error::Authentication.is_not_found());
    }

    /// A wrapper whose only job is to put `inner` one step down a source
    /// chain, as a transport stack does.
    #[derive(Debug)]
    struct Wrapped(io::Error);

    impl std::fmt::Display for Wrapped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("client error (Connect)")
        }
    }

    impl std::error::Error for Wrapped {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }

    #[test]
    fn transport_cause_names_a_refused_connection() {
        let refused = Wrapped(io::Error::from(io::ErrorKind::ConnectionRefused));
        assert_eq!(transport_cause(&refused), TransportCause::ConnectionRefused);
        assert_eq!(
            TransportCause::ConnectionRefused.to_string(),
            "connection refused"
        );
    }

    #[test]
    fn transport_cause_names_a_dns_failure() {
        for text in [
            "dns error",
            "failed to lookup address information: Name or service not known",
        ] {
            let dns = Wrapped(io::Error::other(text));
            assert_eq!(transport_cause(&dns), TransportCause::DnsLookup, "{text}");
        }
        assert_eq!(TransportCause::DnsLookup.to_string(), "DNS lookup failed");
    }

    #[test]
    fn transport_cause_names_a_tls_error_inside_nested_io_errors() {
        let tls = Wrapped(io::Error::other(io::Error::new(
            io::ErrorKind::InvalidData,
            rustls::Error::General("handshake".to_string()),
        )));
        assert_eq!(transport_cause(&tls), TransportCause::TlsHandshake);
    }

    #[test]
    fn transport_cause_falls_back_to_request_failed() {
        let other = Wrapped(io::Error::other("connection reset"));
        assert_eq!(transport_cause(&other), TransportCause::Request);
        assert_eq!(TransportCause::Request.to_string(), "request failed");
    }

    #[test]
    fn outcome_is_unknown_only_when_the_request_may_have_been_acted_on() {
        let unknown = [
            Error::Timeout {
                kind: TimeoutKind::Request,
            },
            Error::Timeout {
                kind: TimeoutKind::Transfer,
            },
            Error::Deserialization {
                endpoint: "/api/v1/indexer",
                source: serde_json::from_str::<String>("{")
                    .expect_err("malformed JSON creates a decoder error")
                    .into(),
            },
            Error::CommandQueued {
                id: CommandId::new(1).expect("positive id"),
                source: Box::new(Error::Authentication),
            },
            Error::api(200, ""),
            Error::api(502, ""),
            Error::api(504, ""),
        ];
        for error in &unknown {
            assert!(error.outcome_unknown(), "{error:?}");
        }
        let known = [
            Error::Timeout {
                kind: TimeoutKind::Connect,
            },
            Error::from(
                reqwest::Client::new()
                    .get("not a URL")
                    .build()
                    .expect_err("invalid URL creates a builder error"),
            ),
            Error::api(500, ""),
            Error::api(503, ""),
            Error::Authentication,
            Error::Forbidden,
            Error::NotFound {
                kind: "tag",
                id: "1".to_string(),
            },
            Error::RateLimited {
                retry_after: Duration::from_secs(1),
            },
            Error::Redirected { status: 302 },
            Error::MissingApiKey,
        ];
        for error in &known {
            assert!(!error.outcome_unknown(), "{error:?}");
        }
    }

    #[test]
    fn timeout_names_its_limit() {
        assert_eq!(
            Error::Timeout {
                kind: TimeoutKind::Connect
            }
            .to_string(),
            "Prowlarr did not answer within the connect timeout"
        );
        assert_eq!(
            Error::Timeout {
                kind: TimeoutKind::Transfer
            }
            .public_message(),
            "Prowlarr did not answer within the transfer timeout"
        );
    }

    #[test]
    fn api_error_extracts_json_message() {
        let err = Error::api(404, r#"{"message":"not found"}"#);
        assert_eq!(err.to_string(), "API error (404): not found");
    }

    #[test]
    fn api_error_falls_back_to_raw_body() {
        let err = Error::api(500, "boom");
        assert_eq!(err.to_string(), "API error (500): boom");
    }

    #[test]
    fn nested_error_message_is_extracted() {
        let err = Error::api(400, r#"{"error":{"message":"bad request"}}"#);
        assert_eq!(err.to_string(), "API error (400): bad request");
    }

    #[test]
    fn validation_shape_names_the_property() {
        let err = Error::api(
            400,
            r#"[{"propertyName":"Name","errorMessage":"is required"}]"#,
        );
        assert_eq!(err.to_string(), "API error (400): Name: is required");
    }

    #[test]
    fn every_validation_failure_is_kept() {
        for (body, expected) in [
            (
                r#"[{"propertyName":"Name","errorMessage":"is required"},
                    {"propertyName":"","errorMessage":"Unable to connect"},
                    {"propertyName":"Port","errorMessage":"must be positive"}]"#,
                "Name: is required; Unable to connect; Port: must be positive",
            ),
            (
                r#"{"errors":{"id":["is not a number","is required"],"name":"is taken"}}"#,
                "id: is not a number; id: is required; name: is taken",
            ),
        ] {
            assert_eq!(
                Error::api(400, body).to_string(),
                format!("API error (400): {expected}")
            );
        }
    }

    #[test]
    fn a_failure_about_a_password_stays_readable() {
        let body =
            r#"[{"propertyName":"Password","errorMessage":"login failed for bob with hunter2"}]"#;
        let secrets = PreparedSecrets::new(&[SecretString::from("hunter2")]);
        assert_eq!(
            Error::api_with_secrets(400, body, &secrets).to_string(),
            "API error (400): Password: login failed for bob with ********"
        );
    }

    #[test]
    fn a_logged_api_message_masks_serialized_and_cross_field_secrets() {
        for (body, secret, expected) in [
            ("12345", "12345", "********"),
            (r#"{"n":1e3,"z":{}}"#, "1000.0", r#"{"n":********,"z":{}}"#),
            (
                r#"{"other":{"nested":["\ntail"]}}"#,
                r"\ntail",
                r#"{"other":{"nested":["********"]}}"#,
            ),
            (
                r#"[{"propertyName":"field","errorMessage":"refused"}]"#,
                "field: refused",
                "********",
            ),
        ] {
            let Error::Api(api) = Error::api_with_secrets(
                500,
                body,
                &PreparedSecrets::new(&[SecretString::from(secret)]),
            ) else {
                panic!("expected API error");
            };
            assert_eq!(api.logged(), expected, "body: {body}");
        }
    }

    #[test]
    fn http_error_exposes_its_source() {
        let source = reqwest::Client::new()
            .get("not a URL")
            .build()
            .expect_err("invalid URL creates a transport error");
        let error = Error::from(source);
        assert_eq!(error.to_string(), "HTTP transport error");
        assert!(error.source().is_some());
    }

    /// Joins the `Display` of `error` and every error in its source chain.
    fn chain_text(error: &Error) -> String {
        let mut text = error.to_string();
        let mut source = error.source();
        while let Some(cause) = source {
            text.push_str(": ");
            text.push_str(&cause.to_string());
            source = cause.source();
        }
        text
    }

    #[test]
    fn alternate_chain_prints_each_cause_once() {
        let http_source = reqwest::Client::new()
            .get("not a URL")
            .build()
            .expect_err("invalid URL creates a transport error");
        let http_text = http_source.to_string();
        let http = format!("{:#}", anyhow::Error::new(Error::from(http_source)));
        assert_eq!(http.matches(&http_text).count(), 1, "{http}");
        assert!(http.starts_with("HTTP transport error: "), "{http}");

        let decoder: DeserializationError = serde_json::from_str::<Vec<String>>("{")
            .expect_err("malformed JSON creates a decoder error")
            .into();
        let decoder_text = decoder.to_string();
        let deserialization = format!(
            "{:#}",
            anyhow::Error::new(Error::Deserialization {
                endpoint: "/api/v1/indexer",
                source: decoder,
            })
        );
        assert_eq!(
            deserialization,
            format!("failed to deserialize response from /api/v1/indexer: {decoder_text}")
        );

        let queued = format!(
            "{:#}",
            anyhow::Error::new(Error::CommandQueued {
                id: CommandId::new(42).expect("positive id"),
                source: Box::new(Error::api(500, "upstream text")),
            })
        );
        assert_eq!(
            queued,
            "command 42 is already queued, but reading its status failed: \
             API error (500): upstream text"
        );
    }

    #[test]
    fn chain_prints_each_cause_once() {
        let http_source = reqwest::Client::new()
            .get("not a URL")
            .build()
            .expect_err("invalid URL creates a transport error");
        let http_text = http_source.to_string();
        assert_eq!(
            chain_text(&Error::from(http_source))
                .matches(&http_text)
                .count(),
            1
        );

        let io = Error::from(io::Error::new(io::ErrorKind::NotFound, "missing.key"));
        assert_eq!(chain_text(&io).matches("missing.key").count(), 1);

        let decoder: DeserializationError = serde_json::from_str::<Vec<String>>("{")
            .expect_err("malformed JSON creates a decoder error")
            .into();
        let decoder_text = decoder.to_string();
        let deserialization = Error::Deserialization {
            endpoint: "/api/v1/indexer",
            source: decoder,
        };
        assert_eq!(
            chain_text(&deserialization)
                .matches(decoder_text.as_str())
                .count(),
            1
        );
    }

    #[test]
    fn public_message_per_variant() {
        let deserialization = Error::Deserialization {
            endpoint: "https://host/api/token/sentinel-body-value",
            source: serde_json::from_str::<String>("{")
                .expect_err("malformed JSON creates a decoder error")
                .into(),
        };
        let http = Error::from(
            reqwest::Client::new()
                .get(format!("not a URL {SENTINEL}"))
                .build()
                .expect_err("invalid URL creates a transport error"),
        );
        let io = Error::from(io::Error::other("missing.key"));
        let invalid_input = Error::InvalidInput {
            field: "indexer_id",
            message: "must be positive".to_string(),
        };
        let config = Error::Config(ConfigError::ApiKeySourceConflict);
        let rate_limited = Error::RateLimited {
            retry_after: Duration::from_secs(5),
        };
        let displayed = [
            Error::Authentication,
            Error::Forbidden,
            Error::NotFound {
                kind: "indexer",
                id: "7".to_string(),
            },
            Error::Timeout {
                kind: TimeoutKind::Request,
            },
            Error::Redirected { status: 302 },
            Error::MissingApiKey,
            rate_limited,
            invalid_input,
            config,
        ]
        .map(|error| {
            let display = error.to_string();
            (error, display)
        });

        let mut cases = vec![
            (
                Error::api(500, &format!("body {SENTINEL}")),
                "Prowlarr API request failed with status 500".to_string(),
            ),
            (
                Error::api(200, "x"),
                "Prowlarr returned an unexpected response".to_string(),
            ),
            (
                Error::api(404, ""),
                "Prowlarr API request failed with status 404".to_string(),
            ),
            (
                deserialization,
                "Prowlarr returned an unexpected response".to_string(),
            ),
            (
                Error::CommandQueued {
                    id: CommandId::new(42).expect("positive id"),
                    source: Box::new(Error::api(500, SENTINEL)),
                },
                "Prowlarr API request failed with status 500; command 42 is already queued"
                    .to_string(),
            ),
            (http, "the request could not be built".to_string()),
            (io, "I/O error: missing.key".to_string()),
        ];
        cases.extend(displayed);

        for (error, expected) in &cases {
            let message = error.public_message();
            assert_eq!(message, expected.as_str(), "for {error:?}");
            assert!(!message.contains(SENTINEL), "leaked: {message}");
        }
    }

    #[test]
    fn invalid_input_names_the_field() {
        let err = Error::InvalidInput {
            field: "prefix",
            message: "must be a JSON object".to_string(),
        };
        assert_eq!(
            err.to_string(),
            "invalid input for prefix: must be a JSON object"
        );
    }

    #[test]
    fn authentication_error_has_a_configuration_hint() {
        assert!(
            Error::Authentication
                .to_string()
                .contains("PROWLARR_API_KEY")
        );
    }
}
