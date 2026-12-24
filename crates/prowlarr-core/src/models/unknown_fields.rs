//! Top-level properties kept from a response without a typed field.
//!
//! Resources that are read and saved back carry these properties so a newer
//! Prowlarr does not lose settings this client does not model yet.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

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
