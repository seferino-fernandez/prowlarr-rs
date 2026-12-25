//! Reads and updates Prowlarr settings through one config-singleton handle.
//!
//! Host, UI and download-client settings share one shape: a single config
//! read from `/api/v1/config/{PATH}` and replaced at
//! `/api/v1/config/{PATH}/{id}`, where `{id}` is the body's own ID.
//! [`ConfigHandle`] writes both operations once for any [`ConfigSingleton`],
//! and [`Settings`] selects the handle for each.

use std::fmt;
use std::marker::PhantomData;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::ProwlarrClient;
use super::request::RequestBody;
use super::route::Route;
use crate::Method;
use crate::models::{DownloadClientConfig, HostConfig, UiConfig};
use crate::{Error, Result};

mod sealed {
    /// Seals [`super::ConfigSingleton`].
    pub trait Sealed {
        /// `/api/v1/config/{PATH}`, spelled out so tracing and
        /// deserialization errors name the concrete route.
        const ROUTE: &'static str;
        /// `/api/v1/config/{PATH}/{id}`
        const ITEM_ROUTE: &'static str;

        /// Returns the raw ID the body is updated at, if it has one.
        fn wire_id(&self) -> Option<i32>;
    }
}

/// A singleton config served by [`ConfigHandle`].
///
/// The trait is sealed: only [`HostConfig`], [`UiConfig`], and
/// [`DownloadClientConfig`] implement it.
pub trait ConfigSingleton: sealed::Sealed + Serialize + DeserializeOwned + Send + Sync {
    /// Route segment after `/api/v1/config/`, such as `host` or `ui`.
    const PATH: &'static str;
}

macro_rules! config_singleton {
    ($config:ty, $path:literal) => {
        impl sealed::Sealed for $config {
            const ROUTE: &'static str = concat!("/api/v1/config/", $path);
            const ITEM_ROUTE: &'static str = concat!("/api/v1/config/", $path, "/{id}");

            fn wire_id(&self) -> Option<i32> {
                self.id.map(|id| id.get())
            }
        }

        impl ConfigSingleton for $config {
            const PATH: &'static str = $path;
        }
    };
}

config_singleton!(HostConfig, "host");
config_singleton!(UiConfig, "ui");
config_singleton!(DownloadClientConfig, "downloadclient");

/// Host settings read and update.
pub type HostSettings<'a> = ConfigHandle<'a, HostConfig>;
/// UI settings read and update.
pub type UiSettings<'a> = ConfigHandle<'a, UiConfig>;
/// Download-client settings read and update.
pub type DownloadClientSettings<'a> = ConfigHandle<'a, DownloadClientConfig>;

/// Host, UI and download-client settings.
#[derive(Clone, Copy, Debug)]
pub struct Settings<'a> {
    client: &'a ProwlarrClient,
}

impl<'a> Settings<'a> {
    pub(crate) const fn new(client: &'a ProwlarrClient) -> Self {
        Self { client }
    }

    /// Returns the read and update operations for config `C`.
    ///
    /// The named accessors such as [`Settings::host`] return the same handle
    /// for their config.
    #[must_use]
    pub const fn section<C: ConfigSingleton>(&self) -> ConfigHandle<'a, C> {
        ConfigHandle::new(self.client)
    }

    /// Returns the host settings read and update.
    #[must_use]
    pub const fn host(&self) -> HostSettings<'a> {
        self.section()
    }

    /// Returns the UI settings read and update.
    #[must_use]
    pub const fn ui(&self) -> UiSettings<'a> {
        self.section()
    }

    /// Returns the download-client settings read and update.
    #[must_use]
    pub const fn download_clients(&self) -> DownloadClientSettings<'a> {
        self.section()
    }
}

/// Provides read and update operations for singleton config `C`.
///
/// Every route is `/api/v1/config/{PATH}...`, where `{PATH}` is
/// [`ConfigSingleton::PATH`].
pub struct ConfigHandle<'a, C> {
    client: &'a ProwlarrClient,
    config: PhantomData<fn() -> C>,
}

impl<C> Clone for ConfigHandle<'_, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for ConfigHandle<'_, C> {}

impl<C> fmt::Debug for ConfigHandle<'_, C> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ConfigHandle")
            .field("config", &std::any::type_name::<C>())
            .field("client", self.client)
            .finish()
    }
}

impl<'a, C> ConfigHandle<'a, C> {
    const fn new(client: &'a ProwlarrClient) -> Self {
        Self {
            client,
            config: PhantomData,
        }
    }
}

impl<C: ConfigSingleton> ConfigHandle<'_, C> {
    /// Reads the config.
    ///
    /// `GET /api/v1/config/{PATH}`
    ///
    /// # Errors
    ///
    /// Returns [`Error::Http`] for transport failures, [`Error::Timeout`] when
    /// Prowlarr does not answer within the connect or request limit,
    /// [`Error::Redirected`] for HTTP 3xx, [`Error::Authentication`] for HTTP
    /// 401, [`Error::Forbidden`] for HTTP 403, [`Error::RateLimited`] for HTTP
    /// 429, [`Error::Api`] for other non-success statuses, and
    /// [`Error::Deserialization`] when a successful response does not match its
    /// documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future only discards the response.
    pub async fn get(&self) -> Result<C> {
        self.client
            .call(Method::GET, Route::fixed(C::ROUTE), &[], RequestBody::None)
            .await?
            .json()
    }

    /// Replaces the config at the body's ID and returns the saved config.
    ///
    /// `PUT /api/v1/config/{PATH}/{id}`
    ///
    /// Request secrets are masked in error bodies, not in the returned config.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] before sending a request when the body
    /// has no ID. Returns [`Error::Http`] for transport failures,
    /// [`Error::Timeout`] when Prowlarr does not answer within the connect or
    /// request limit, [`Error::Redirected`] for HTTP 3xx,
    /// [`Error::Authentication`] for HTTP 401, [`Error::Forbidden`] for HTTP
    /// 403, [`Error::RateLimited`] for HTTP 429, [`Error::Api`] for other
    /// non-success statuses, and [`Error::Deserialization`] when a successful
    /// response does not match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is not cancel safe. Prowlarr may replace the settings
    /// after the request is sent even if the future is dropped.
    pub async fn update(&self, body: &C) -> Result<C> {
        let id = body.wire_id().ok_or_else(|| Error::InvalidInput {
            field: "id",
            message: "must be present to update settings".to_string(),
        })?;
        self.client
            .call(
                Method::PUT,
                Route::new(C::ITEM_ROUTE, [id.to_string()]),
                &[],
                RequestBody::json(body),
            )
            .await?
            .json()
    }
}
