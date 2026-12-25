//! Abstracts environment-variable access for configuration loading.
//!
//! [`SystemEnv`](crate::env::SystemEnv) reads the process environment, while
//! [`MapEnv`](crate::env::MapEnv) supplies a deterministic in-memory source.
//! [`crate::config::Config`] accepts the [`Env`](crate::env::Env) abstraction so
//! callers can load configuration without mutating the process environment.
//!
//! The [`env_non_empty`](crate::env::env_non_empty),
//! [`env_non_empty_u64`](crate::env::env_non_empty_u64), and
//! [`env_non_empty_bool`](crate::env::env_non_empty_bool) helpers implement the
//! value semantics used by `PROWLARR_*` variables: an unset or empty value
//! falls back to the file value or default, while a set but malformed value is
//! a typed [`ConfigError::InvalidEnv`](crate::error::ConfigError::InvalidEnv).

use std::collections::HashMap;
use std::ffi::OsString;

use crate::error::ConfigError;

/// Supplies raw environment-variable values to configuration loaders.
///
/// The production impl ([`SystemEnv`]) reads from the real process
/// environment. Test fakes ([`MapEnv`]) hold an in-memory map.
pub trait Env {
    /// Returns the raw value for `key`, or `None` if unset.
    ///
    /// Empty strings round-trip as `Some("")`. Call sites that want to treat
    /// empty as missing should layer [`env_non_empty`] on top.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::InvalidEnv`] when the value is set but is not
    /// valid UTF-8, so that it is never mistaken for an unset one.
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError>;
}

/// Reads [`Env`] values from the current process environment.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnv;

impl Env for SystemEnv {
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError> {
        text(key, std::env::var_os(key))
    }
}

/// Reads `value`, the value of `key`, as UTF-8 text.
fn text(key: &str, value: Option<OsString>) -> Result<Option<String>, ConfigError> {
    value
        .map(|value| {
            value
                .into_string()
                .map_err(|_unreadable| invalid(key, EXPECTED_TEXT))
        })
        .transpose()
}

/// Stores deterministic [`Env`] values without modifying the process environment.
///
/// Missing keys return `None`. Empty strings remain present as `Some("")` to
/// match [`SystemEnv`].
#[derive(Debug, Default, Clone)]
pub struct MapEnv {
    vars: HashMap<String, String>,
}

impl MapEnv {
    /// Creates an empty environment-variable map.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::env::{Env, MapEnv};
    ///
    /// let env = MapEnv::new();
    /// assert_eq!(env.get("PROWLARR_API_KEY")?, None);
    /// # Ok::<(), prowlarr_core::error::ConfigError>(())
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts a value and returns the map for further additions.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::env::{Env, MapEnv};
    ///
    /// let env = MapEnv::new().with("PROWLARR_BASE_URL", "https://example.test");
    /// assert_eq!(
    ///     env.get("PROWLARR_BASE_URL")?.as_deref(),
    ///     Some("https://example.test")
    /// );
    /// # Ok::<(), prowlarr_core::error::ConfigError>(())
    /// ```
    #[must_use]
    pub fn with<K, V>(mut self, key: K, value: V) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        self.vars.insert(key.into(), value.into());
        self
    }
}

impl Env for MapEnv {
    fn get(&self, key: &str) -> Result<Option<String>, ConfigError> {
        Ok(self.vars.get(key).cloned())
    }
}

/// Returns the value of `key` from `env` if it is set and non-empty.
///
/// Treats empty strings as "unset" so a `FOO=` line in a `.env` file or a
/// cleared-but-not-unset shell variable does not clobber a value coming from
/// TOML or defaults.
///
/// # Examples
///
/// ```
/// use prowlarr_core::env::{MapEnv, env_non_empty};
///
/// let env = MapEnv::new().with("SET", "value").with("EMPTY", "");
/// assert_eq!(env_non_empty(&env, "SET")?.as_deref(), Some("value"));
/// assert_eq!(env_non_empty(&env, "EMPTY")?, None);
/// # Ok::<(), prowlarr_core::error::ConfigError>(())
/// ```
///
/// # Errors
///
/// Returns the error of [`Env::get`].
pub fn env_non_empty(env: &impl Env, key: &str) -> Result<Option<String>, ConfigError> {
    Ok(env.get(key)?.filter(|value| !value.is_empty()))
}

/// Describes the values [`Env::get`] can read.
const EXPECTED_TEXT: &str = "UTF-8 text";

/// Describes the values [`env_non_empty_u64`] accepts.
pub const EXPECTED_U64: &str = "a non-negative whole number";

/// Describes the values [`env_non_empty_bool`] accepts.
pub const EXPECTED_BOOL: &str = "1/true/yes/on or 0/false/no/off (case-insensitive, trimmed)";

/// Returns the value of `key` from `env` parsed as `u64`, if set.
///
/// Builds on [`env_non_empty`]: unset or empty values return `Ok(None)`,
/// leaving the caller's current value untouched. A set value that is not a
/// whole number is an error rather than a silent fallback.
///
/// # Examples
///
/// ```
/// use prowlarr_core::env::{MapEnv, env_non_empty_u64};
/// use prowlarr_core::error::ConfigError;
///
/// let env = MapEnv::new().with("TIMEOUT", "30").with("INVALID", "3O");
/// assert_eq!(env_non_empty_u64(&env, "TIMEOUT")?, Some(30));
/// assert_eq!(env_non_empty_u64(&env, "UNSET")?, None);
/// assert!(matches!(
///     env_non_empty_u64(&env, "INVALID"),
///     Err(ConfigError::InvalidEnv { ref var, .. }) if var == "INVALID"
/// ));
/// # Ok::<(), ConfigError>(())
/// ```
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key` when the value is set,
/// non-empty and not a valid `u64`.
pub fn env_non_empty_u64(env: &impl Env, key: &str) -> Result<Option<u64>, ConfigError> {
    env_non_empty(env, key)?
        .map(|value| {
            value
                .parse()
                .map_err(|_parse_error| invalid(key, EXPECTED_U64))
        })
        .transpose()
}

/// Returns the value of `key` from `env` parsed as a boolean, if set.
///
/// Accepts `1`/`true`/`yes`/`on` (case-insensitive, trimmed) as `true` and
/// `0`/`false`/`no`/`off` as `false`. Unset or empty values return
/// `Ok(None)`, leaving the caller's current value untouched.
///
/// # Examples
///
/// ```
/// use prowlarr_core::env::{MapEnv, env_non_empty_bool};
/// use prowlarr_core::error::ConfigError;
///
/// let env = MapEnv::new().with("ENABLED", "YES").with("DISABLED", "off");
/// assert_eq!(env_non_empty_bool(&env, "ENABLED")?, Some(true));
/// assert_eq!(env_non_empty_bool(&env, "DISABLED")?, Some(false));
/// assert!(env_non_empty_bool(&MapEnv::new().with("FLAG", "maybe"), "FLAG").is_err());
/// # Ok::<(), ConfigError>(())
/// ```
///
/// # Errors
///
/// Returns [`ConfigError::InvalidEnv`] naming `key` when the value is set,
/// non-empty and not one of the accepted spellings.
pub fn env_non_empty_bool(env: &impl Env, key: &str) -> Result<Option<bool>, ConfigError> {
    let Some(value) = env_non_empty(env, key)? else {
        return Ok(None);
    };
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(Some(true)),
        "0" | "false" | "no" | "off" => Ok(Some(false)),
        _ => Err(invalid(key, EXPECTED_BOOL)),
    }
}

/// Builds the error for a set environment variable with a malformed value.
pub(crate) fn invalid(key: &str, expected: &'static str) -> ConfigError {
    ConfigError::InvalidEnv {
        var: key.to_string(),
        expected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_value_that_is_not_text_is_an_error_not_unset() {
        use std::os::unix::ffi::OsStringExt as _;

        let error = text("KEY", Some(OsString::from_vec(b"sentinel-\xff".to_vec()))).unwrap_err();
        assert_eq!(error.to_string(), "invalid KEY: expected UTF-8 text");
        assert_eq!(text("KEY", None).unwrap(), None);
    }

    #[test]
    fn bool_recognizes_false_spellings() {
        let env = MapEnv::new().with("FLAG", "off");
        assert_eq!(env_non_empty_bool(&env, "FLAG").unwrap(), Some(false));
    }

    #[test]
    fn bool_rejects_unrecognized_value() {
        let env = MapEnv::new().with("FLAG", "maybe");
        let error = env_non_empty_bool(&env, "FLAG").unwrap_err();
        assert!(
            matches!(
                error,
                ConfigError::InvalidEnv { ref var, expected: EXPECTED_BOOL } if var == "FLAG"
            ),
            "{error:?}"
        );
        assert!(!error.to_string().contains("maybe"), "{error}");
    }

    #[test]
    fn bool_unset_or_empty_key_is_none() {
        assert_eq!(env_non_empty_bool(&MapEnv::new(), "FLAG").unwrap(), None);
        let env = MapEnv::new().with("FLAG", "");
        assert_eq!(env_non_empty_bool(&env, "FLAG").unwrap(), None);
    }

    #[test]
    fn u64_rejects_malformed_value_and_keeps_empty_as_unset() {
        let env = MapEnv::new()
            .with("N", "3O")
            .with("NEG", "-1")
            .with("EMPTY", "");
        for key in ["N", "NEG"] {
            let error = env_non_empty_u64(&env, key).unwrap_err();
            assert!(
                matches!(
                    error,
                    ConfigError::InvalidEnv { ref var, expected: EXPECTED_U64 } if var == key
                ),
                "{error:?}"
            );
        }
        assert_eq!(env_non_empty_u64(&env, "EMPTY").unwrap(), None);
    }
}
