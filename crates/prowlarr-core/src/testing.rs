//! Answers requests from memory and records them, for tests of code built on
//! the client.
//!
//! Available with the `test-util` feature and not covered by semver. Pass an
//! [`InMemory`] to
//! [`ProwlarrClientBuilder::transport`](crate::ProwlarrClientBuilder::transport),
//! queue responses by method and route template, run the code under test, and
//! read back the exact requests it made.
//!
//! [`InMemory`]: crate::testing::InMemory
//!
//! ```
//! use prowlarr_core::testing::{InMemory, PreparedBody};
//! use prowlarr_core::{Method, ProwlarrClient, SecretString};
//!
//! # async fn run() -> prowlarr_core::Result<()> {
//! let server = InMemory::new();
//! server.respond_json(
//!     Method::GET,
//!     "/api/v1/system/status",
//!     200,
//!     &serde_json::json!({"version": "2.0.0"}),
//! );
//! let client = ProwlarrClient::builder()
//!     .api_key(SecretString::from("test-key"))
//!     .transport(server.clone())
//!     .build()?;
//!
//! let status = client.system().status().await?;
//!
//! assert_eq!(status.version.as_deref(), Some("2.0.0"));
//! let requests = server.requests();
//! assert_eq!(requests[0].path, "/api/v1/system/status");
//! assert_eq!(requests[0].body, PreparedBody::None);
//! # Ok(())
//! # }
//! # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(run()).unwrap();
//! ```

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use futures_util::future::BoxFuture;

use crate::client::transport::{RawResponse, Transport};
use crate::{Method, Result};

pub use crate::client::transport::{PreparedBody, PreparedRequest};

/// The status of the response to a request no response was queued for.
pub const UNMATCHED_STATUS: u16 = 599;

/// Records requests and answers them with responses queued by method and
/// route template.
///
/// Clones share the same responses and recorded requests.
#[derive(Clone, Debug, Default)]
pub struct InMemory {
    state: Arc<Mutex<State>>,
}

#[derive(Debug, Default)]
struct State {
    responses: HashMap<(Method, &'static str), VecDeque<Canned>>,
    delays: HashMap<(Method, &'static str), Duration>,
    requests: Vec<PreparedRequest>,
}

#[derive(Clone, Debug)]
struct Canned {
    status: u16,
    body: Bytes,
}

impl InMemory {
    /// Creates a transport with no responses and no recorded requests.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queues a response for requests with `method` to the route template
    /// `route`, such as `/api/v1/indexer/{id}`.
    ///
    /// Responses for one method and route are served in the order they were
    /// queued, and the last one repeats. A request with no queued response is
    /// answered with status [`UNMATCHED_STATUS`] and a body naming its method
    /// and route template.
    pub fn respond(
        &self,
        method: Method,
        route: &'static str,
        status: u16,
        body: impl Into<Bytes>,
    ) {
        self.state()
            .responses
            .entry((method, route))
            .or_default()
            .push_back(Canned {
                status,
                body: body.into(),
            });
    }

    /// Queues a JSON response, like [`InMemory::respond`].
    pub fn respond_json(
        &self,
        method: Method,
        route: &'static str,
        status: u16,
        body: &serde_json::Value,
    ) {
        self.respond(method, route, status, body.to_string());
    }

    /// Delays every response to `method` on `route` by `delay`.
    ///
    /// Delays are measured on the Tokio clock, so paused-time tests can order
    /// responses and observe concurrent requests. A request is recorded when
    /// it arrives, before its delay.
    pub fn delay(&self, method: Method, route: &'static str, delay: Duration) {
        self.state().delays.insert((method, route), delay);
    }

    /// Returns the requests received so far, in arrival order.
    #[must_use]
    pub fn requests(&self) -> Vec<PreparedRequest> {
        self.state().requests.clone()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn answer(&self, request: PreparedRequest) -> (RawResponse, Duration) {
        let mut state = self.state();
        let key = (request.method.clone(), request.route);
        let canned = state.responses.get_mut(&key).and_then(|queue| {
            if queue.len() > 1 {
                queue.pop_front()
            } else {
                queue.front().cloned()
            }
        });
        let canned = canned.unwrap_or_else(|| Canned {
            status: UNMATCHED_STATUS,
            body: format!(
                "no response queued for {} {}",
                request.method, request.route
            )
            .into(),
        });
        let delay = state.delays.get(&key).copied().unwrap_or_default();
        state.requests.push(request);
        let response = RawResponse {
            status: canned.status,
            headers: Vec::new(),
            body: canned.body,
        };
        (response, delay)
    }
}

impl Transport for InMemory {
    fn send(
        &self,
        request: PreparedRequest,
        _upload: Option<reqwest::Body>,
    ) -> BoxFuture<'_, Result<RawResponse>> {
        let (response, delay) = self.answer(request);
        Box::pin(async move {
            if !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            Ok(response)
        })
    }
}
