//! Top-level properties kept from a response without a typed field.
//!
//! Resources that are read and saved back carry these properties so a newer
//! Prowlarr does not lose settings this client does not model yet.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::redact::PreparedSecrets;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
/// Holds JSON properties that a resource received but does not model.
///
/// The properties serialize back unchanged next to the typed fields, so a
/// resource read from Prowlarr and saved again keeps them. They are not typed
/// API: their names and values can change with the server version. `Debug`
/// output masks credential-like values.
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
    /// Masks submitted secrets in kept properties without touching typed fields.
    pub(crate) fn scrub_request_secrets(&mut self, secrets: &PreparedSecrets) {
        let mut value = Value::Object(std::mem::take(&mut self.0));
        secrets.scrub_json(&mut value);
        if let Value::Object(properties) = value {
            self.0 = properties;
        }
    }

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
        let mut json = Value::Object(self.0.clone());
        crate::redact::redact_json(&mut json);
        formatter.debug_tuple("UnknownFields").field(&json).finish()
    }
}

pub(crate) use self::sealed::{SuccessBody, Token};

mod sealed {
    use serde::Deserialize;
    use serde::de::DeserializeOwned;
    use serde_json::Value;

    use super::UnknownFields;
    use crate::models::{
        AppProfile, Application, Backup, Command, CustomFilter, DevelopmentConfig, DownloadClient,
        DownloadClientConfig, Health, History, HistoryPage, HostConfig, Indexer, IndexerCategory,
        IndexerProxy, IndexerStats, IndexerStatus, LogFile, LogPage, Notification, Ping,
        ProviderActionResult, Release, RestartResult, RestoreResult, ShutdownResult, SystemStatus,
        Tag, TagDetails, Task, UiConfig, Update,
    };
    use crate::redact::PreparedSecrets;

    /// Proof that a [`SuccessBody`] method is called from inside the crate.
    ///
    /// The type is reachable from a public bound, through
    /// [`crate::client::ProviderResource`], but its field is crate-private and
    /// no public item returns one, so code outside the crate cannot call a
    /// method that takes it.
    #[derive(Clone, Copy)]
    pub struct Token(pub(crate) ());

    /// A JSON success body the client decodes.
    ///
    /// Decoding masks the request's secrets in what the type keeps without
    /// modelling it, and nowhere else: typed fields are never touched, so a
    /// decoded resource saved back stays byte-identical. Every type the
    /// client decodes implements this once, so no endpoint chooses a
    /// scrubbing decoder. The trait is crate-private, but it is a supertrait
    /// of the public [`crate::client::ProviderResource`]; every method takes a
    /// [`Token`], which only the crate can build, so none is callable from
    /// outside the crate.
    pub trait SuccessBody: DeserializeOwned {
        /// Decodes `bytes`, then masks `secrets` in the kept unknown fields.
        ///
        /// # Errors
        ///
        /// Returns the decoder error when `bytes` is not valid JSON for `Self`.
        fn decode(
            bytes: &[u8],
            secrets: &PreparedSecrets,
            token: Token,
        ) -> serde_json::Result<Self> {
            let mut body: Self = serde_json::from_slice(bytes)?;
            body.visit_unknown_fields(&mut |fields| fields.scrub_request_secrets(secrets), token);
            Ok(body)
        }

        /// Visits every [`UnknownFields`] the body keeps. Types that keep none
        /// visit nothing.
        fn visit_unknown_fields(
            &mut self,
            _visit: &mut dyn FnMut(&mut UnknownFields),
            _token: Token,
        ) {
        }
    }

    impl<T: SuccessBody> SuccessBody for Vec<T> {
        fn visit_unknown_fields(
            &mut self,
            visit: &mut dyn FnMut(&mut UnknownFields),
            token: Token,
        ) {
            for item in self {
                item.visit_unknown_fields(visit, token);
            }
        }
    }

    /// An action result is opaque JSON that the client does not model at all,
    /// so the whole value is scrubbed, keys and string values at every depth.
    impl SuccessBody for ProviderActionResult {
        fn decode(
            bytes: &[u8],
            secrets: &PreparedSecrets,
            _token: Token,
        ) -> serde_json::Result<Self> {
            let mut value: Value = serde_json::from_slice(bytes)?;
            secrets.scrub_json(&mut value);
            Self::deserialize(value)
        }
    }

    macro_rules! keeps_unknown_fields {
        ($($model:ty),* $(,)?) => {
            $(
                impl SuccessBody for $model {
                    fn visit_unknown_fields(
                        &mut self,
                        visit: &mut dyn FnMut(&mut UnknownFields),
                        _token: Token,
                    ) {
                        visit(&mut self.extra);
                    }
                }
            )*
        };
    }

    macro_rules! keeps_no_unknown_fields {
        ($($model:ty),* $(,)?) => {
            $(impl SuccessBody for $model {})*
        };
    }

    keeps_unknown_fields!(
        Application,
        AppProfile,
        CustomFilter,
        DevelopmentConfig,
        DownloadClient,
        DownloadClientConfig,
        HostConfig,
        Indexer,
        IndexerProxy,
        Notification,
        Tag,
        UiConfig,
    );

    keeps_no_unknown_fields!(
        Backup,
        Command,
        Health,
        History,
        HistoryPage,
        IndexerCategory,
        IndexerStats,
        IndexerStatus,
        LogFile,
        LogPage,
        Ping,
        Release,
        RestartResult,
        RestoreResult,
        ShutdownResult,
        SystemStatus,
        TagDetails,
        Task,
        Update,
    );
}
