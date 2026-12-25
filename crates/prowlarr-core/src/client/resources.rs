//! Serves every CRUD resource through one generic handle.
//!
//! [`Resources`] writes `list`, `get`, `create`, `update`, and `delete` once
//! for any [`Resource`]. The five providers, application profiles, and tags
//! are its instances. Capabilities only some resources have are layered on
//! top: provider tests, actions, and schemas for any
//! [`ProviderResource`](super::ProviderResource), bulk operations for any
//! [`BulkProvider`](super::BulkProvider), and resource-specific reads in
//! inherent impls on the concrete handle, such as
//! [`Tags::list_details`](super::Tags::list_details).

use std::fmt;
use std::marker::PhantomData;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::ProwlarrClient;
use super::request::{QueryPair, RequestBody};
use super::route::Route;
use crate::Method;
use crate::models::{
    AppProfile, AppProfileId, Application, ApplicationId, DownloadClient, DownloadClientId,
    Indexer, IndexerId, IndexerProxy, IndexerProxyId, Notification, NotificationId, Tag, TagId,
};
use crate::{Error, ForceSave, Result};

mod sealed {
    /// Seals [`super::Resource`].
    ///
    /// The route templates are spelled out per resource so tracing and
    /// deserialization errors name the concrete route.
    pub trait Sealed {
        /// `/api/v1/{PATH}`
        const COLLECTION_ROUTE: &'static str;
        /// `/api/v1/{PATH}/{id}`
        const ITEM_ROUTE: &'static str;
        /// `/api/v1/{PATH}/schema`
        const SCHEMA_ROUTE: &'static str;
        /// `/api/v1/{PATH}/test`
        const TEST_ROUTE: &'static str;
        /// `/api/v1/{PATH}/testall`
        const TEST_ALL_ROUTE: &'static str;
        /// `/api/v1/{PATH}/action/{name}`
        const ACTION_ROUTE: &'static str;
        /// `/api/v1/{PATH}/bulk`
        const BULK_ROUTE: &'static str;

        /// Returns the raw ID the body carries, if it has one.
        fn wire_id(&self) -> Option<i32>;
        /// Returns the first unmodelled key that Prowlarr, which ignores the
        /// case of keys, reads as the ID too.
        fn other_id_key(&self) -> Option<&str>;
    }

    /// Seals [`super::SaveOptions`] and turns the options into the query
    /// pairs a create or update sends.
    pub trait SealedSaveOptions {
        fn query_pairs(self) -> Vec<(&'static str, String)>;
    }
}

/// Options a resource's create and update send as query pairs.
///
/// The trait is sealed: only [`ForceSave`], which sends
/// `forceSave={true|false}`, and `()`, which sends no query, implement it.
pub trait SaveOptions: sealed::SealedSaveOptions + Copy + Send + Sync {}

impl sealed::SealedSaveOptions for ForceSave {
    fn query_pairs(self) -> Vec<QueryPair> {
        vec![("forceSave", bool::from(self).to_string())]
    }
}

impl SaveOptions for ForceSave {}

impl sealed::SealedSaveOptions for () {
    fn query_pairs(self) -> Vec<QueryPair> {
        Vec::new()
    }
}

impl SaveOptions for () {}

/// A resource served by the generic [`Resources`] handle.
///
/// Every route is `/api/v1/{PATH}...`. Create and update send the query pairs
/// of [`Resource::SaveOptions`]: the five providers take [`ForceSave`] and
/// send `forceSave`, while application profiles and tags take `()` and send
/// no query.
///
/// The trait is sealed: only [`Indexer`], [`IndexerProxy`], [`Application`],
/// [`DownloadClient`], [`Notification`], [`AppProfile`], and [`Tag`]
/// implement it.
pub trait Resource: sealed::Sealed + Serialize + DeserializeOwned + Send + Sync {
    /// Typed identifier of a persisted resource.
    type Id: Copy + fmt::Display + DeserializeOwned + Send + Sync;

    /// Options create and update send as query pairs: [`ForceSave`] for
    /// providers, `()` for resources whose saves take no options.
    type SaveOptions: SaveOptions;

    /// Route segment after `/api/v1/`, such as `indexer` or `tag`.
    const PATH: &'static str;

    /// Human-readable resource name, the `kind` of a
    /// [`crate::Error::NotFound`].
    const NOUN: &'static str;
}

macro_rules! resource {
    ($resource:ty, $id:ty, $options:ty, $path:literal, $noun:literal) => {
        impl sealed::Sealed for $resource {
            const COLLECTION_ROUTE: &'static str = concat!("/api/v1/", $path);
            const ITEM_ROUTE: &'static str = concat!("/api/v1/", $path, "/{id}");
            const SCHEMA_ROUTE: &'static str = concat!("/api/v1/", $path, "/schema");
            const TEST_ROUTE: &'static str = concat!("/api/v1/", $path, "/test");
            const TEST_ALL_ROUTE: &'static str = concat!("/api/v1/", $path, "/testall");
            const ACTION_ROUTE: &'static str = concat!("/api/v1/", $path, "/action/{name}");
            const BULK_ROUTE: &'static str = concat!("/api/v1/", $path, "/bulk");

            fn wire_id(&self) -> Option<i32> {
                self.id.map(|id| id.get())
            }

            fn other_id_key(&self) -> Option<&str> {
                self.extra
                    .iter()
                    .map(|(key, _)| key.as_str())
                    .find(|key| key.eq_ignore_ascii_case("id"))
            }
        }

        impl Resource for $resource {
            type Id = $id;
            type SaveOptions = $options;
            const PATH: &'static str = $path;
            const NOUN: &'static str = $noun;
        }
    };
}

resource!(Indexer, IndexerId, ForceSave, "indexer", "indexer");
resource!(
    IndexerProxy,
    IndexerProxyId,
    ForceSave,
    "indexerproxy",
    "indexer proxy"
);
resource!(
    Application,
    ApplicationId,
    ForceSave,
    "applications",
    "application"
);
resource!(
    DownloadClient,
    DownloadClientId,
    ForceSave,
    "downloadclient",
    "download client"
);
resource!(
    Notification,
    NotificationId,
    ForceSave,
    "notification",
    "notification"
);
resource!(
    AppProfile,
    AppProfileId,
    (),
    "appprofile",
    "application profile"
);
resource!(Tag, TagId, (), "tag", "tag");

/// Reads and persistence operations for resource `R`.
///
/// Every route is `/api/v1/{PATH}...`, where `{PATH}` is [`Resource::PATH`].
/// Every operation borrows its request body.
pub struct Resources<'a, R> {
    pub(super) client: &'a ProwlarrClient,
    resource: PhantomData<fn() -> R>,
}

impl<R> Clone for Resources<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Resources<'_, R> {}

impl<R> fmt::Debug for Resources<'_, R> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Resources")
            .field("resource", &std::any::type_name::<R>())
            .field("client", self.client)
            .finish()
    }
}

impl<'a, R> Resources<'a, R> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self {
            client,
            resource: PhantomData,
        }
    }
}

impl<R: Resource> Resources<'_, R> {
    /// Reads every persisted resource without contacting an external service.
    ///
    /// `GET /api/v1/{PATH}`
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
    pub async fn list(&self) -> Result<Vec<R>> {
        self.client
            .call(
                Method::GET,
                Route::fixed(R::COLLECTION_ROUTE),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads one persisted resource without contacting an external service.
    ///
    /// `GET /api/v1/{PATH}/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::NotFound`] for HTTP 404,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn get(&self, id: R::Id) -> Result<R> {
        self.client
            .call(
                Method::GET,
                Route::new(R::ITEM_ROUTE, [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting(R::NOUN, &id)
            .json()
    }

    /// Persists a new resource. A provider may test its external service
    /// before saving.
    ///
    /// `POST /api/v1/{PATH}`, with the query pairs of `options`:
    /// `?forceSave={force}` for providers, none for application profiles and
    /// tags.
    ///
    /// The SDK does not confirm or retry this persistence operation.
    ///
    /// Request secrets are masked in error bodies, not in the returned resource.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] for locally invalid endpoint
    /// data, [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::NotFound`] for HTTP 404,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Prowlarr may persist the resource after
    /// the request is sent even if the future is dropped.
    pub async fn create(&self, body: &R, options: R::SaveOptions) -> Result<R> {
        self.client
            .call(
                Method::POST,
                Route::fixed(R::COLLECTION_ROUTE),
                &sealed::SealedSaveOptions::query_pairs(options),
                RequestBody::json(body),
            )
            .await?
            .json()
    }

    /// Replaces a persisted resource. A provider may test its external
    /// service before saving.
    ///
    /// `PUT /api/v1/{PATH}/{id}`, with the query pairs of `options`:
    /// `?forceSave={force}` for providers, none for application profiles and
    /// tags.
    ///
    /// Prowlarr replaces the resource the body names, whatever the route says,
    /// so a body with another ID than `id` is refused. A body without one is
    /// sent, and Prowlarr takes the ID from the route.
    ///
    /// The SDK does not confirm or retry this persistence operation.
    ///
    /// Request secrets are masked in error bodies, not in the returned resource.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::InvalidInput`] before sending a request when the
    /// body has another ID than `id`, or spells that key in another case.
    /// Returns [`crate::Error::Http`] for
    /// transport failures, [`crate::Error::Timeout`] when Prowlarr does not
    /// answer within the connect or request limit, [`crate::Error::Redirected`]
    /// for HTTP 3xx, [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::NotFound`] for HTTP 404,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Prowlarr may replace the resource after
    /// the request is sent even if the future is dropped.
    pub async fn update(&self, id: R::Id, body: &R, options: R::SaveOptions) -> Result<R> {
        let id_text = id.to_string();
        if let Some(key) = body.other_id_key() {
            return Err(Error::InvalidInput {
                field: "id",
                message: format!("the body has `{key}`, which Prowlarr reads as `id`; use `id`"),
            });
        }
        if let Some(body_id) = body.wire_id().map(|body_id| body_id.to_string())
            && body_id != id_text
        {
            return Err(Error::InvalidInput {
                field: "id",
                message: format!("the body has id {body_id}, but the update is for {id_text}"),
            });
        }
        self.client
            .call(
                Method::PUT,
                Route::new(R::ITEM_ROUTE, [id_text]),
                &sealed::SealedSaveOptions::query_pairs(options),
                RequestBody::json(body),
            )
            .await?
            .targeting(R::NOUN, &id)
            .json()
    }

    /// Permanently deletes one persisted resource.
    ///
    /// `DELETE /api/v1/{PATH}/{id}`
    ///
    /// The SDK does not confirm or retry this deletion.
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::RateLimited`]
    /// for HTTP 429, [`crate::Error::NotFound`] for HTTP 404, or
    /// [`crate::Error::Api`] for other non-success statuses.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Prowlarr may delete the resource after
    /// the request is sent even if the future is dropped.
    pub async fn delete(&self, id: R::Id) -> Result<()> {
        self.client
            .call(
                Method::DELETE,
                Route::new(R::ITEM_ROUTE, [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting(R::NOUN, &id)
            .empty()
    }
}
