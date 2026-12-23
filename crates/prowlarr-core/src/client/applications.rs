//! Adds application-only workflows and the nested application-profile workflow.
//!
//! [`Applications`] gets the shared resource and provider operations from
//! [`Resources`]. This module adds
//! [`Applications::sync_check`]. Use [`Applications::profiles`] to access the
//! nested [`AppProfiles`] workflow, the generic handle for application
//! profiles plus their single-template read.

use super::application_sync_check::{self, ApplicationSyncCheck, ApplicationSyncCheckOptions};
use super::providers::{Applications, Indexers};
use super::request::RequestBody;
use super::resources::Resources;
use super::route::Route;
use super::{AllowedCommand, Commands, Tags};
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
    /// eligible to receive, optionally after running an application indexer
    /// sync.
    ///
    /// `GET /api/v1/applications`, `GET /api/v1/indexer`,
    /// `GET /api/v1/tag/detail`, `POST /api/v1/applications/testall`, and,
    /// when `options.sync` is set, `POST /api/v1/command` followed by
    /// `GET /api/v1/command/{id}` until the sync finishes or the timeout
    /// elapses.
    ///
    /// Eligibility follows tag eligibility: an application with sync level
    /// `addOnly` or `fullSync` and no tags is eligible for every enabled
    /// indexer, one with tags is eligible for the enabled indexers that share
    /// at least one tag with it, and any other application is eligible for
    /// none. Prowlarr also skips indexers with invalid settings and
    /// applications in failure backoff, which the report does not model.
    ///
    /// A failed application test is a result, not an error. A sync that fails
    /// or is still running when the timeout elapses is reported in
    /// [`ApplicationSyncCheck::sync`]; check its `status`. Without
    /// `options.sync`, no command is queued.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape. Returns
    /// [`crate::Error::InvalidInput`] when Prowlarr lists an application,
    /// enabled indexer, or application tag without a positive id, or queues
    /// the sync without one. Returns [`crate::Error::CommandQueued`] with the
    /// queued id when a sync status read fails; the sync may still be running.
    ///
    /// When several requests fail, the first failure is returned. A failed read
    /// does not stop the application tests from being sent.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. The application tests and the sync may
    /// continue after their requests are sent even if the future is dropped.
    pub async fn sync_check(
        &self,
        options: ApplicationSyncCheckOptions,
    ) -> Result<ApplicationSyncCheck> {
        let indexers = Indexers::new(self.client);
        let tags = Tags::new(self.client);
        let (applications, indexers, tags, results) = tokio::try_join!(
            self.list(),
            indexers.list(),
            tags.list_details(),
            self.test_all(),
        )?;
        let mut report = application_sync_check::build(applications, indexers, tags, results)?;

        if let Some(sync) = options.sync {
            report.sync = Some(
                Commands::new(self.client)
                    .run_and_wait(
                        AllowedCommand::ApplicationIndexerSync {
                            force_sync: sync.force_sync,
                        },
                        sync.wait,
                    )
                    .await?,
            );
        }
        Ok(report)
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
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape.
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
