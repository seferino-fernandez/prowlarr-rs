//! Adds application-only workflows and the nested application-profile workflow.
//!
//! [`Applications`] gets the shared resource and provider operations from
//! [`Resources`]. This module adds
//! [`Applications::sync_check`]. Use [`Applications::profiles`] to access the
//! nested [`AppProfiles`] workflow, the generic handle for application
//! profiles plus their single-template read.

use super::Tags;
use super::application_sync_check::{self, ApplicationSyncCheck};
use super::providers::{Applications, Indexers};
use super::request::RequestBody;
use super::resources::Resources;
use super::route::Route;
use crate::Method;
use crate::Result;
use crate::models::AppProfile;

impl<'a> Applications<'a> {
    /// Returns the nested application-profile workflow.
    #[must_use]
    pub const fn profiles(&self) -> AppProfiles<'a> {
        AppProfiles::new(self.client)
    }

    /// Tests every application and reports which enabled indexers each one is
    /// eligible to receive. Nothing is synced: to sync, run
    /// [`AllowedCommand::ApplicationIndexerSync`](super::AllowedCommand::ApplicationIndexerSync)
    /// with [`Commands::run`](super::Commands::run).
    ///
    /// `GET /api/v1/applications`, `GET /api/v1/indexer`,
    /// `GET /api/v1/tag/detail`, and `POST /api/v1/applications/testall`.
    ///
    /// Eligibility follows tag eligibility: an application with sync level
    /// `addOnly` or `fullSync` and no tags is eligible for every enabled
    /// indexer, one with tags is eligible for the enabled indexers that share
    /// at least one tag with it, and any other application is eligible for
    /// none. Prowlarr also skips indexers with invalid settings and
    /// applications in failure backoff, which the report does not model.
    ///
    /// A failed application test is a result, not an error.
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
    /// match its documented JSON shape. A [`crate::Error::Api`] with a success
    /// status means that Prowlarr listed an application or an enabled indexer
    /// without an id.
    ///
    /// When several requests fail, the first failure is returned. A failed read
    /// does not stop the application tests from being sent.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. The application tests may continue
    /// after their request is sent even if the future is dropped.
    pub async fn sync_check(&self) -> Result<ApplicationSyncCheck> {
        let indexers = Indexers::new(self.client);
        let tags = Tags::new(self.client);
        let (applications, indexers, tags, results) = tokio::try_join!(
            self.list(),
            indexers.list(),
            tags.list_details(),
            self.test_all(),
        )?;
        application_sync_check::build(applications, indexers, tags, results)
    }
}

/// Nested application-profile reads and persistence operations.
///
/// Creates and updates send no query, because an application profile's
/// [`Resource::SaveOptions`](super::Resource::SaveOptions) is `()`.
pub type AppProfiles<'a> = Resources<'a, AppProfile>;

impl AppProfiles<'_> {
    /// Reads exactly one application-profile schema template, not a collection.
    ///
    /// `GET /api/v1/appprofile/schema`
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
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn schemas(&self) -> Result<AppProfile> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/appprofile/schema"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }
}
