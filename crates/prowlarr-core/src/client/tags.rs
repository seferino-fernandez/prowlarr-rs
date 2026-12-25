//! Adds the tag-usage reads to the generic tag handle.
//!
//! [`Tags`] gets list, get, create, update, and delete from
//! [`Resources`]. This module adds the detail reads, which report the IDs of
//! the resources that use each tag.

use super::request::RequestBody;
use super::resources::Resources;
use super::route::Route;
use crate::Method;
use crate::models::{Tag, TagDetails, TagId};

/// Tag reads and persistence, plus the tag-usage reads.
///
/// Creates and updates send no query, because a tag's
/// [`Resource::SaveOptions`](super::Resource::SaveOptions) is `()`.
pub type Tags<'a> = Resources<'a, Tag>;

impl Tags<'_> {
    /// Lists every tag with the IDs of the resources that use it.
    ///
    /// `GET /api/v1/tag/detail`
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
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn list_details(&self) -> crate::Result<Vec<TagDetails>> {
        self.client
            .call(
                Method::GET,
                Route::fixed("/api/v1/tag/detail"),
                &[],
                RequestBody::None,
            )
            .await?
            .json()
    }

    /// Reads one persisted tag with the IDs of the resources that use it.
    ///
    /// `GET /api/v1/tag/detail/{id}`
    ///
    /// # Errors
    ///
    /// Returns [`crate::Error::Http`] for transport failures,
    /// [`crate::Error::Timeout`] when Prowlarr does not answer within the
    /// connect or request limit, [`crate::Error::Redirected`] for HTTP 3xx,
    /// [`crate::Error::Authentication`] for HTTP 401,
    /// [`crate::Error::Forbidden`] for HTTP 403, [`crate::Error::NotFound`] for
    /// HTTP 404, [`crate::Error::RateLimited`] for HTTP 429,
    /// [`crate::Error::Api`] for other non-success statuses, and
    /// [`crate::Error::Deserialization`] when a successful response does not
    /// match its documented JSON shape.
    ///
    /// # Cancel safety
    ///
    /// This method is cancel safe. Dropping its future discards any partial
    /// response without changing client state.
    pub async fn get_details(&self, id: TagId) -> crate::Result<TagDetails> {
        self.client
            .call(
                Method::GET,
                Route::new("/api/v1/tag/detail/{id}", [id.to_string()]),
                &[],
                RequestBody::None,
            )
            .await?
            .targeting("tag", &id)
            .json()
    }
}
