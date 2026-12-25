//! Layers the provider-only capabilities on the generic resource handle.
//!
//! Indexers, indexer proxies, applications, download clients, and
//! notifications share one wire shape. Their reads and persistence come from
//! [`Resources`]; this module adds schemas, tests, and actions once for any
//! [`ProviderResource`], and the bulk operations once for any
//! [`BulkProvider`]. Save, test, and action operations can contact external
//! services.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;

use super::request::{RequestBody, Response};
use super::resources::{Resource, Resources};
use super::route::Route;
use crate::Method;
use crate::models::{
    Application, ApplicationBulk, DownloadClient, DownloadClientBulk, Indexer, IndexerBulk,
    IndexerProxy, Notification, Page, PageSize, ProviderActionResult, ProviderTestAllResult,
    ProviderTestResult, RecordPage,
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

/// Chooses implementation templates by name.
///
/// A template must match every filter that is set; the default keeps all.
///
/// # Examples
///
/// ```
/// use prowlarr_core::SchemaFilter;
///
/// let filter = SchemaFilter::default().name("tracker").implementation("Cardigann");
///
/// assert_eq!(filter.name.as_deref(), Some("tracker"));
/// assert_eq!(filter.implementation.as_deref(), Some("Cardigann"));
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct SchemaFilter {
    /// Part of the template's `name`, `definitionName` or
    /// `implementationName`, ignoring case.
    pub name: Option<String>,
    /// The template's exact `implementation` or `implementationName`.
    pub implementation: Option<String>,
}

impl SchemaFilter {
    /// Keeps templates with `value` in one of their names, ignoring case.
    #[must_use]
    pub fn name(mut self, value: impl Into<String>) -> Self {
        self.name = Some(value.into());
        self
    }

    /// Keeps templates of exactly the implementation `value`.
    #[must_use]
    pub fn implementation(mut self, value: impl Into<String>) -> Self {
        self.implementation = Some(value.into());
        self
    }

    fn keeps(&self, template: &RawValue) -> bool {
        if *self == Self::default() {
            return true;
        }
        let Ok(names) = serde_json::from_str::<TemplateNames>(template.get()) else {
            return false;
        };
        let name_matches = self.name.as_ref().is_none_or(|part| {
            let part = part.to_lowercase();
            [
                &names.name,
                &names.definition_name,
                &names.implementation_name,
            ]
            .into_iter()
            .filter_map(|name| name.as_str())
            .any(|name| name.to_lowercase().contains(&part))
        });
        let implementation_matches = self.implementation.as_ref().is_none_or(|exact| {
            [&names.implementation, &names.implementation_name]
                .into_iter()
                .filter_map(|name| name.as_str())
                .any(|name| name == exact)
        });
        name_matches && implementation_matches
    }
}

/// The names of a template that [`SchemaFilter`] matches.
///
/// Each is read as any JSON value: one that isn't text matches nothing, and
/// can't fail a search that the template has no part in.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct TemplateNames {
    name: Value,
    definition_name: Value,
    implementation: Value,
    implementation_name: Value,
}

impl<R: ProviderResource> Resources<'_, R> {
    /// Reads templates for every supported implementation of the resource.
    ///
    /// `GET /api/v1/{PATH}/schema`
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
    pub async fn schemas(&self) -> Result<Vec<R>> {
        self.schema_response().await?.json()
    }

    /// Reads one page of the implementation templates that `filter` keeps.
    ///
    /// `GET /api/v1/{PATH}/schema`
    ///
    /// Prowlarr has no paging for this route and always sends every template.
    /// Only the templates on the page are decoded, which makes this much
    /// cheaper than [`Self::schemas`] for indexers, with their hundreds of
    /// templates.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403,
    /// [`crate::Error::RateLimited`] for HTTP 429, [`crate::Error::Api`] for
    /// other non-success statuses, and [`crate::Error::Deserialization`] when
    /// a successful response is not a JSON array or a template on the page
    /// does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn schemas_page(
        &self,
        filter: &SchemaFilter,
        page: Page,
        page_size: PageSize,
    ) -> Result<RecordPage<R>> {
        self.schema_response()
            .await?
            .json_page(page, page_size, |template| filter.keeps(template))
    }

    async fn schema_response(&self) -> Result<Response> {
        self.client
            .call(
                Method::GET,
                Route::fixed(R::SCHEMA_ROUTE),
                &[],
                RequestBody::None,
            )
            .await
    }

    /// Tests a candidate resource and may contact its external service.
    ///
    /// `POST /api/v1/{PATH}/test?forceTest={force}`
    ///
    /// The SDK does not confirm or retry this external operation. HTTP 400 is
    /// a typed negative test outcome rather than an error. Its validation
    /// messages are as Prowlarr sent them and can repeat a submitted value.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] for locally invalid endpoint
    /// data, [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape. Provider validation failures are
    /// returned inside [`ProviderTestResult`].
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. The external test may continue after the
    /// request is sent even if the future is dropped.
    pub async fn test(&self, body: &R, force: ForceTest) -> Result<ProviderTestResult> {
        self.client
            .call(
                Method::POST,
                Route::fixed(R::TEST_ROUTE).result_on_400(),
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
    /// result arrays are typed negative test outcomes rather than errors.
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
    /// match its documented JSON shape. Individual provider validation failures
    /// are returned in the successful result.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. External tests may continue after the
    /// request is sent even if the future is dropped.
    pub async fn test_all(&self) -> Result<Vec<ProviderTestAllResult<R::Id>>> {
        self.client
            .call(
                Method::POST,
                Route::fixed(R::TEST_ALL_ROUTE).result_on_400(),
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
    /// retry this external operation. The result is as Prowlarr sent it and
    /// can repeat a submitted value.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] for the field `path` before
    /// sending a request when `name` is empty, `.` or `..`, or holds a tab or
    /// line break. Returns
    /// [`crate::Error::Http`] for transport failures, [`crate::Error::Timeout`]
    /// when Prowlarr does not answer within the connect or request limit,
    /// [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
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
    /// Returns [`crate::Error::InvalidInput`] for locally invalid endpoint
    /// data, [`crate::Error::Http`] for transport failures,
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
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, or [`crate::Error::Api`] for other non-success statuses.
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
