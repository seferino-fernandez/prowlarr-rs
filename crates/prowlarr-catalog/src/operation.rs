//! The trait every curated operation implements.

use std::future::Future;

use prowlarr_core::ProwlarrClient;
use serde::Serialize;
use serde_json::Value;

use crate::{Failure, Spec};

/// One curated operation.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The shared result.
    type Output: Serialize + Send;
    /// Names, policy and default view.
    const SPEC: Spec;

    /// Runs the operation against Prowlarr.
    ///
    /// # Errors
    ///
    /// Returns the client's error.
    fn call(
        client: &ProwlarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Self::Output, prowlarr_core::Error>> + Send;

    /// Runs the operation and serializes its result to JSON, without masking
    /// it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when the call fails and
    /// [`Failure::Serialize`] when the result cannot be serialized.
    fn handle(
        client: &ProwlarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Value, Failure>> + Send {
        async move { Ok(serde_json::to_value(Self::call(client, params).await?)?) }
    }
}
