//! Layers the provider-only capabilities on the generic resource handle.
//!
//! Indexers, indexer proxies, applications, download clients, and
//! notifications share one wire shape. Their reads and persistence come from
//! [`Resources`]; this module adds schemas, tests, and actions once for any
//! [`ProviderResource`], and the bulk operations once for any
//! [`BulkProvider`]. Save, test, and action operations can contact external
//! services.

use serde::Serialize;

use super::request::RequestBody;
use super::resources::{Resource, Resources};
use super::route::Route;
use crate::Method;
use crate::models::{
    Application, ApplicationBulk, DownloadClient, DownloadClientBulk, Indexer, IndexerBulk,
    IndexerProxy, Notification, ProviderActionResult, ProviderTestAllResult, ProviderTestResult,
};
use crate::{ForceSave, ForceTest, Result};

/// A provider resource: a [`Resource`] whose saves take [`ForceSave`] and
/// which also has schemas, tests, and actions.
///
/// The trait is sealed: its supertrait [`Resource`] is sealed, and only
/// [`Indexer`], [`IndexerProxy`], [`Application`], [`DownloadClient`], and
/// [`Notification`] implement it.
pub trait ProviderResource: Resource<SaveOptions = ForceSave> {}

impl ProviderResource for Indexer {}
impl ProviderResource for IndexerProxy {}
impl ProviderResource for Application {}
impl ProviderResource for DownloadClient {}
impl ProviderResource for Notification {}

/// A provider resource with `/bulk` update and delete routes.
///
/// The trait is sealed: only [`Indexer`], [`Application`], and
/// [`DownloadClient`] implement it.
pub trait BulkProvider: ProviderResource {
    /// Bulk request body selecting resources by raw wire IDs.
    type Bulk: Serialize + Sync;
}

impl BulkProvider for Indexer {
    type Bulk = IndexerBulk;
}

impl BulkProvider for Application {
    type Bulk = ApplicationBulk;
}

impl BulkProvider for DownloadClient {
    type Bulk = DownloadClientBulk;
}

/// Configured-indexer reads, persistence, diagnostics, and external operations.
pub type Indexers<'a> = Resources<'a, Indexer>;
/// Nested configured indexer-proxy reads, persistence, and external operations.
pub type IndexerProxies<'a> = Resources<'a, IndexerProxy>;
/// Downstream-application reads, persistence, bulk operations, tests, and actions.
pub type Applications<'a> = Resources<'a, Application>;
/// Download-client reads, persistence, bulk operations, tests, and actions.
pub type DownloadClients<'a> = Resources<'a, DownloadClient>;
/// Notification reads, persistence, tests, and actions.
pub type Notifications<'a> = Resources<'a, Notification>;

impl<R: ProviderResource> Resources<'_, R> {
    /// Reads templates for every supported implementation of the resource.
    ///
    /// `GET /api/v1/{PATH}/schema`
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
    pub async fn schemas(&self) -> Result<Vec<R>> {
        self.client
            .call(
                Method::GET,
                Route::fixed(R::SCHEMA_ROUTE),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Tests a candidate resource and may contact its external service.
    ///
    /// `POST /api/v1/{PATH}/test?forceTest={force}`
    ///
    /// The SDK does not confirm or retry this external operation. HTTP 400 is
    /// a typed negative test outcome rather than an error. Every secret the
    /// submitted body carries, and the API key, are scrubbed from the
    /// returned validation messages.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] for locally invalid endpoint data,
    /// [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape. Provider
    /// validation failures are returned inside [`ProviderTestResult`].
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. The external test may continue after the
    /// request is sent even if the future is dropped.
    pub async fn test(&self, body: &R, force: ForceTest) -> Result<ProviderTestResult> {
        self.client
            .call(
                Method::POST,
                Route::fixed(R::TEST_ROUTE),
                &[("forceTest", bool::from(force).to_string())],
                RequestBody::json(body),
            )
            .await?
            .provider_test()
    }

    /// Tests every saved resource and may contact their external services.
    ///
    /// `POST /api/v1/{PATH}/testall`
    ///
    /// The SDK does not confirm or retry these external operations. HTTP 400
    /// result arrays are typed negative test outcomes rather than errors. With
    /// no submitted body to name the exact secrets, the message of every
    /// failure on a sensitive property, such as `ApiKey`, is masked whole.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape. Individual
    /// provider validation failures are returned in the successful result.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. External tests may continue after the
    /// request is sent even if the future is dropped.
    pub async fn test_all(&self) -> Result<Vec<ProviderTestAllResult<R::Id>>> {
        self.client
            .call(
                Method::POST,
                Route::fixed(R::TEST_ALL_ROUTE),
                &[],
                RequestBody::None,
            )
            .await?
            .provider_test_all::<R::Id>()
    }

    /// Runs a named implementation-specific action that may contact the
    /// resource's external service.
    ///
    /// `POST /api/v1/{PATH}/action/{name}`
    ///
    /// `name` is sent as one encoded path segment. The SDK does not confirm or
    /// retry this external operation. Every secret the submitted body carries,
    /// and the API key, are scrubbed from the string values and object keys of
    /// the returned result.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] for the field `path` before
    /// sending a request when `name` is empty, `.` or `..`.
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. The named action may continue after the
    /// request is sent even if the future is dropped.
    pub async fn action(&self, name: &str, body: &R) -> Result<ProviderActionResult> {
        self.client
            .call(
                Method::POST,
                Route::new(R::ACTION_ROUTE, [name]),
                &[],
                RequestBody::json(body),
            )
            .await?
            .json()
    }
}

impl<R: BulkProvider> Resources<'_, R> {
    /// Persists one bulk update across the resources selected by raw wire IDs.
    ///
    /// `PUT /api/v1/{PATH}/bulk`
    ///
    /// Prowlarr returns every resource updated by the bulk operation. The SDK
    /// does not confirm or retry this persistence operation.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] for locally invalid endpoint data,
    /// [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when a
    /// successful response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Prowlarr may persist the bulk update
    /// after the request is sent even if the future is dropped.
    pub async fn bulk_update(&self, body: &R::Bulk) -> Result<Vec<R>> {
        self.client
            .call(
                Method::PUT,
                Route::fixed(R::BULK_ROUTE),
                &[],
                RequestBody::json(body),
            )
            .await?
            .json()
    }

    /// Permanently deletes the resources selected by the bulk body.
    ///
    /// `DELETE /api/v1/{PATH}/bulk`
    ///
    /// The SDK does not confirm or retry this bulk deletion.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::RateLimited`] for HTTP 429, or [`crate::Error::Api`] for
    /// other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Prowlarr may delete some or all selected
    /// resources after the request is sent even if the future is dropped.
    pub async fn bulk_delete(&self, body: &R::Bulk) -> Result<()> {
        self.client
            .call(
                Method::DELETE,
                Route::fixed(R::BULK_ROUTE),
                &[],
                RequestBody::json(body),
            )
            .await?
            .empty()
    }
}
