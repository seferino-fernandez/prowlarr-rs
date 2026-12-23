//! The trait every curated operation implements.

use std::future::Future;

use prowlarr_core::ProwlarrClient;
use prowlarr_core::redact::Redacted;
use serde::Serialize;

use crate::{Failure, Spec};

/// One curated operation.
pub trait Operation: Sized + 'static {
    /// The typed input [`Operation::call`] takes.
    type Params: Send;
    /// The shared result, before redaction.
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

    /// Runs the operation and redacts its result once.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Core`] when the call fails and
    /// [`Failure::Serialize`] when the result cannot be serialized.
    fn handle(
        client: &ProwlarrClient,
        params: Self::Params,
    ) -> impl Future<Output = Result<Redacted<Self::Output>, Failure>> + Send {
        async move { Ok(Redacted::new(&Self::call(client, params).await?)?) }
    }
}
