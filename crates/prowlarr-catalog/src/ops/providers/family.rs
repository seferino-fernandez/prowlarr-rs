//! What a provider family supplies, and the help text built from it.

use std::fmt::Debug;
use std::str::FromStr;

use prowlarr_core::client::{BulkProvider, ProviderResource};
use serde::Serialize;
use serde::de::DeserializeOwned;

#[cfg(feature = "cli")]
use crate::{CliFace, Text, View};

/// One family operation's id and title.
#[derive(Clone, Copy, Debug)]
pub struct OperationText {
    /// Snake-case operation id.
    pub id: &'static str,
    /// Human-readable title.
    pub title: &'static str,
}

/// The text of a family's nine shared operations.
#[derive(Clone, Copy, Debug)]
pub struct FamilyOperationText {
    /// `list` operation.
    pub list: OperationText,
    /// `get` operation.
    pub get: OperationText,
    /// `create` operation.
    pub create: OperationText,
    /// `update` operation.
    pub update: OperationText,
    /// `delete` operation.
    pub delete: OperationText,
    /// `schema` operation.
    pub schema: OperationText,
    /// `test` operation.
    pub test: OperationText,
    /// `test_all` operation.
    pub test_all: OperationText,
    /// `action` operation.
    pub action: OperationText,
}

/// A provider family: its vocabulary, views and operation text.
pub trait Family:
    ProviderResource<
        Id: Copy + FromStr<Err = prowlarr_core::Error> + Debug + Serialize + Send + Sync + 'static,
    > + Serialize
    + DeserializeOwned
    + Send
    + Sync
    + 'static
{
    /// CLI command group.
    const GROUP: &'static str;
    /// Noun used for one resource.
    const SINGULAR: &'static str;
    /// Noun used for multiple resources.
    const PLURAL: &'static str;
    /// Indefinite article preceding the singular noun.
    const ARTICLE: &'static str;
    /// Hyphenated noun used in modifiers.
    const ADJECTIVE: &'static str;
    /// CamelCase noun that names the ids in a [`Receipt`](crate::Receipt).
    const RECEIPT_NOUN: &'static str;
    /// Projection of configured resources.
    #[cfg(feature = "cli")]
    const LIST_VIEW: View;
    /// Projection of implementation templates.
    #[cfg(feature = "cli")]
    const SCHEMA_VIEW: View;
    /// Model name in body decoding errors.
    const MODEL: &'static str;
    /// Operation text.
    const OPERATION_TEXT: FamilyOperationText;

    /// The persisted id as an integer.
    fn id_value(id: Self::Id) -> i32;

    /// The persisted id of a positive integer.
    ///
    /// # Errors
    ///
    /// Returns [`prowlarr_core::Error::InvalidInput`] when `value` is not
    /// positive.
    fn id(value: i32) -> prowlarr_core::Result<Self::Id>;
}

/// A provider family with bulk update and delete.
pub trait BulkFamily:
    Family + BulkProvider<Bulk: DeserializeOwned + Send + Sync + 'static>
{
    /// Text of the bulk update operation.
    const BULK_UPDATE: OperationText;
    /// Text of the bulk delete operation.
    const BULK_DELETE: OperationText;
    /// Bulk model name in body decoding errors.
    const BULK_MODEL: &'static str;

    /// The ids a bulk body selects.
    fn bulk_ids(bulk: &Self::Bulk) -> Vec<i64>;
}

#[cfg(feature = "cli")]
pub(super) const fn face(
    group: &'static str,
    name: &'static str,
    about: fn() -> String,
    order: usize,
    view: View,
) -> CliFace {
    CliFace {
        group,
        name,
        about: Text::Computed(about),
        long_about: None,
        after_long_help: None,
        display_order: Some(order),
        shortcut: None,
        view,
    }
}

#[cfg(feature = "cli")]
pub(super) fn list_about<K: Family>() -> String {
    format!("List configured {}", K::PLURAL)
}
#[cfg(feature = "cli")]
pub(super) fn list_examples<K: Family>() -> String {
    format!(
        "Examples:\n  prowlarr {group} list\n  prowlarr -o json {group} list",
        group = K::GROUP
    )
}
#[cfg(feature = "cli")]
pub(super) fn get_about<K: Family>() -> String {
    format!("Show one configured {} by id", K::SINGULAR)
}
#[cfg(feature = "cli")]
pub(super) fn create_about<K: Family>() -> String {
    format!(
        "Create {} {} from a complete JSON document",
        K::ARTICLE,
        K::SINGULAR
    )
}
#[cfg(feature = "cli")]
pub(super) fn update_about<K: Family>() -> String {
    format!(
        "Replace {} {} using an independent route id and complete JSON document",
        K::ARTICLE,
        K::SINGULAR
    )
}
#[cfg(feature = "cli")]
pub(super) fn delete_about<K: Family>() -> String {
    format!("Permanently delete one {}", K::SINGULAR)
}
#[cfg(feature = "cli")]
pub(super) fn schema_about<K: Family>() -> String {
    format!(
        "List templates for supported {} implementations",
        K::ADJECTIVE
    )
}
#[cfg(feature = "cli")]
pub(super) fn test_about<K: Family>() -> String {
    format!(
        "Test a complete candidate {} definition without saving it",
        K::ADJECTIVE
    )
}
#[cfg(feature = "cli")]
pub(super) fn test_all_about<K: Family>() -> String {
    format!("Test every saved {}", K::SINGULAR)
}
#[cfg(feature = "cli")]
pub(super) fn action_about<K: Family>() -> String {
    format!(
        "Run an exact named {} action with a complete {} body",
        K::ADJECTIVE,
        K::ADJECTIVE
    )
}
#[cfg(feature = "cli")]
pub(super) fn bulk_update_about<K: Family>() -> String {
    format!(
        "Update selected {} from a complete bulk JSON document",
        K::PLURAL
    )
}
#[cfg(feature = "cli")]
pub(super) fn bulk_delete_about<K: Family>() -> String {
    format!(
        "Permanently delete selected {} from a complete bulk JSON document",
        K::PLURAL
    )
}
