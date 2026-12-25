//! Properties kept from a response without a typed field.
//!
//! Every response model carries them, so nothing Prowlarr sends is lost when
//! the model serializes again, and a resource that is read and saved back
//! keeps the settings of a newer Prowlarr.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{
    Application, DownloadClient, DownloadClientCategory, History, Indexer, IndexerCapability,
    IndexerCategory, IndexerProxy, IndexerStatus, Notification, ProviderField, ProviderMessage,
    Release, SelectOption,
};
use crate::redact::MASKED_VALUE;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
/// Holds JSON properties that a resource received but does not model.
///
/// The properties serialize back unchanged next to the typed fields, so a
/// resource read from Prowlarr and saved again keeps them. They are not typed
/// API: their names and values can change with the server version. `Debug`
/// output names them but masks every value, because Prowlarr can repeat a
/// submitted secret in any of them.
///
/// Resources fill this field only by deserialization, which never puts a
/// property the resource models into it. There is deliberately no
/// conversion from a map: a hand-built map could hold a modeled key, and that
/// key would then serialize twice and could override the typed field. The
/// same applies to an `UnknownFields` deserialized on its own and assigned to
/// a resource's `extra`, so don't do that.
///
/// # Examples
///
/// ```
/// use prowlarr_core::models::Tag;
///
/// # fn main() -> Result<(), serde_json::Error> {
/// let tag: Tag = serde_json::from_value(serde_json::json!({
///     "id": 1,
///     "label": "movies",
///     "color": "blue"
/// }))?;
/// assert_eq!(tag.extra.get("color"), Some(&serde_json::json!("blue")));
/// assert_eq!(serde_json::to_value(&tag)?["color"], "blue");
/// # Ok(())
/// # }
/// ```
///
/// There is no conversion from a map, so this does not compile:
///
/// ```compile_fail
/// let _ = prowlarr_core::models::UnknownFields::from(serde_json::Map::new());
/// ```
pub struct UnknownFields(Map<String, Value>);

impl UnknownFields {
    /// Returns the value kept for `key`, if any.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// Iterates over the kept properties.
    pub fn iter(&self) -> serde_json::map::Iter<'_> {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a UnknownFields {
    type Item = (&'a String, &'a Value);
    type IntoIter = serde_json::map::Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl UnknownFields {
    /// Reports whether no properties were kept.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns the number of kept properties.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns the kept properties as a JSON map.
    #[must_use]
    pub fn into_inner(self) -> Map<String, Value> {
        self.0
    }
}

impl std::fmt::Debug for UnknownFields {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_map()
            .entries(self.0.keys().map(|key| (key, MASKED_VALUE)))
            .finish()
    }
}

/// Masks what `Debug` output never shows, before a model is printed.
///
/// A model serializes for its `Debug` output, which leaves nothing to tell a
/// modelled property from an unmodelled one, so they are masked first.
pub(crate) trait MaskForDebug {
    /// Replaces the value of every provider field and unmodelled property,
    /// nested ones included.
    fn mask_for_debug(&mut self);
}

impl MaskForDebug for UnknownFields {
    fn mask_for_debug(&mut self) {
        for value in self.0.values_mut() {
            *value = Value::String(MASKED_VALUE.to_string());
        }
    }
}

impl<T: MaskForDebug> MaskForDebug for Option<T> {
    fn mask_for_debug(&mut self) {
        if let Some(value) = self {
            value.mask_for_debug();
        }
    }
}

impl<T: MaskForDebug> MaskForDebug for Vec<T> {
    fn mask_for_debug(&mut self) {
        for value in self {
            value.mask_for_debug();
        }
    }
}

/// Implements [`MaskForDebug`] for models, each listed with its fields that
/// hold other models.
macro_rules! mask_for_debug {
    ($($model:ty { $($nested:ident),* })*) => {$(
        impl MaskForDebug for $model {
            fn mask_for_debug(&mut self) {
                self.extra.mask_for_debug();
                $(self.$nested.mask_for_debug();)*
            }
        }
    )*};
}

mask_for_debug! {
    Application { fields, message, presets }
    DownloadClient { fields, message, presets, categories }
    Indexer { fields, message, presets, capabilities, status }
    IndexerProxy { fields, message, presets }
    Notification { fields, message, presets }
    DownloadClientCategory {}
    History {}
    IndexerCapability { categories }
    IndexerCategory { sub_categories }
    IndexerStatus {}
    ProviderMessage {}
    Release { categories }
    SelectOption {}
}

/// Prowlarr marks many credentials `normal`, so no value is shown.
impl MaskForDebug for ProviderField {
    fn mask_for_debug(&mut self) {
        if let Some(value) = &mut self.value {
            *value = Value::String(MASKED_VALUE.to_string());
        }
        self.extra.mask_for_debug();
        self.select_options.mask_for_debug();
    }
}
