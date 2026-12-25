//! The trait every curated operation implements.

use std::future::Future;

use prowlarr_core::ProwlarrClient;
use serde::Serialize;

use crate::Spec;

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
}
