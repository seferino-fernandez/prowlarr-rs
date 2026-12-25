//! Sends prepared requests over HTTP with reqwest.

use std::time::Duration;

use futures_util::future::BoxFuture;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use super::transport::{PreparedBody, PreparedRequest, RawResponse, Transport};
use crate::Result;
use crate::error::{Error, MAX_ERROR_MESSAGE_BYTES, TimeoutKind};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const API_KEY_HEADER: HeaderName = HeaderName::from_static("x-api-key");
const USER_AGENT: &str = concat!("prowlarr-rs/", env!("CARGO_PKG_VERSION"));

/// The only code that builds reqwest requests.
pub(super) struct HttpTransport {
    http: reqwest::Client,
    base_url: url::Url,
    /// The `X-Api-Key` value to attach to each request, set only when the
    /// caller supplied the HTTP client and so it carries no default header.
    request_key: Option<HeaderValue>,
    timeout: Duration,
    transfer_timeout: Duration,
}

/// What [`HttpTransport::new`] needs besides the base URL and time limits.
pub(super) struct HttpSettings {
    pub(super) base_url: url::Url,
    pub(super) key_header: HeaderValue,
    pub(super) http: Option<reqwest::Client>,
    pub(super) timeout: Duration,
    pub(super) transfer_timeout: Duration,
}

impl HttpTransport {
    /// Builds the transport, and its own reqwest client unless `settings`
    /// supplies one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Http`] when the HTTP client cannot be constructed.
    pub(super) fn new(settings: HttpSettings) -> Result<Self> {
        let (http, request_key) = match settings.http {
            Some(http) => (http, Some(settings.key_header)),
            None => (
                own_http_client(settings.key_header, &settings.base_url)?,
                None,
            ),
        };
        Ok(Self {
            http,
            base_url: settings.base_url,
            request_key,
            timeout: settings.timeout,
            transfer_timeout: settings.transfer_timeout,
        })
    }

    fn url(&self, request: &PreparedRequest) -> url::Url {
        let mut url = self.base_url.clone();
        let prefix = url.path().trim_end_matches('/').to_owned();
        url.set_path(&[prefix.as_str(), request.path.as_str()].concat());
        if !request.query.is_empty() {
            url.query_pairs_mut().extend_pairs(&request.query);
        }
        url
    }

    async fn round_trip(
        &self,
        request: PreparedRequest,
        upload: Option<reqwest::Body>,
    ) -> Result<RawResponse> {
        let limit = match request.timeout {
            TimeoutKind::Transfer => self.transfer_timeout,
            TimeoutKind::Connect | TimeoutKind::Request => self.timeout,
        };
        let kind = request.timeout;
        let result_on_400 = request.result_on_400;
        let mut builder = self
            .http
            .request(request.method.clone(), self.url(&request))
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .timeout(limit);
        if let Some(key) = &self.request_key {
            builder = builder.header(API_KEY_HEADER, key.clone());
        }
        builder = match request.body {
            PreparedBody::None => builder,
            PreparedBody::Json(bytes) => builder
                .header(
                    reqwest::header::CONTENT_TYPE,
                    HeaderValue::from_static("application/json"),
                )
                .body(bytes),
            PreparedBody::Multipart { filename } => {
                let part = reqwest::multipart::Part::stream(upload.unwrap_or_default())
                    .file_name(filename)
                    .mime_str("application/octet-stream")?;
                builder.multipart(reqwest::multipart::Form::new().part("file", part))
            }
        };
        let mut response = builder
            .send()
            .await
            .map_err(|source| Error::transport(source, kind))?;
        let status = response.status();
        let headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect();
        let has_result =
            status.is_success() || (result_on_400 && status == reqwest::StatusCode::BAD_REQUEST);
        let body = if has_result {
            response
                .bytes()
                .await
                .map_err(|source| Error::transport(source, kind))?
        } else {
            read_capped(&mut response).await
        };
        Ok(RawResponse {
            status: status.as_u16(),
            headers,
            body,
        })
    }
}

/// Stands for the body of a failed response that could not be read whole.
///
/// The part that was read is dropped, because a secret cut in two would not be
/// found and masked.
const UNREADABLE_ERROR_BODY: &[u8] = b"the error response could not be read";

/// Reads a failed response's body, stopping one byte past the error-body
/// cap so that an oversized body is never held whole.
///
/// A read that fails gives [`UNREADABLE_ERROR_BODY`] instead of an error, so
/// the response keeps its status.
async fn read_capped(response: &mut reqwest::Response) -> bytes::Bytes {
    let limit = MAX_ERROR_MESSAGE_BYTES + 1;
    let mut body = Vec::new();
    while body.len() < limit {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                let take = limit.saturating_sub(body.len()).min(chunk.len());
                body.extend_from_slice(chunk.get(..take).unwrap_or_default());
            }
            Ok(None) => break,
            Err(_unreadable) => return bytes::Bytes::from_static(UNREADABLE_ERROR_BODY),
        }
    }
    body.into()
}

impl Transport for HttpTransport {
    fn send(
        &self,
        request: PreparedRequest,
        upload: Option<reqwest::Body>,
    ) -> BoxFuture<'_, Result<RawResponse>> {
        Box::pin(self.round_trip(request, upload))
    }
}

fn own_http_client(key_header: HeaderValue, base_url: &url::Url) -> Result<reqwest::Client> {
    let headers = HeaderMap::from_iter([(API_KEY_HEADER, key_header)]);
    // reqwest keeps default headers, `X-Api-Key` included, when it follows
    // a redirect to another origin, so redirects are never followed.
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .default_headers(headers)
        .connect_timeout(CONNECT_TIMEOUT);
    // A proxy cannot reach this machine's loopback address on the client's
    // behalf, so routing a local Prowlarr through one only breaks requests.
    if is_loopback(base_url) {
        builder = builder.no_proxy();
    }
    Ok(builder.build()?)
}

/// Reports whether `url` names `localhost` or a loopback IP address.
fn is_loopback(url: &url::Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(address)) => address.is_loopback(),
        Some(url::Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::is_loopback;

    #[test]
    fn only_localhost_and_loopback_addresses_are_loopback() {
        for (base_url, loopback) in [
            ("http://localhost:9696", true),
            ("http://127.0.0.1:9696", true),
            ("http://127.8.9.10", true),
            ("http://[::1]:9696", true),
            ("http://prowlarr.lan:9696", false),
            ("http://192.168.1.10:9696", false),
            ("http://[2001:db8::1]", false),
        ] {
            let url = url::Url::parse(base_url).unwrap();
            assert_eq!(is_loopback(&url), loopback, "{base_url}");
        }
    }
}
