//! Loads API-client configuration from TOML and `PROWLARR_*` variables.
//!
//! [`Config::load`] resolves each key in this precedence order, from highest
//! to lowest: [`ConfigOverrides`] (the command-line layer), `PROWLARR_*`,
//! `PROWLARR_*_FILE`, `config.toml`, then defaults. For the API key only the
//! winning layer is read, so a lower layer's secret file is never opened. The
//! config file itself is always checked, so a value of the wrong type in it
//! fails the load even when a higher layer overrides it. Secret files are read
//! during loading and surrounding whitespace is removed.
//!
//! Every value is validated while the [`Config`] is built: the base URL is a
//! [`BaseUrl`], and a set but malformed `PROWLARR_*`
//! value is a typed [`ConfigError`](crate::error::ConfigError) naming the
//! variable rather than a silent fallback. The file is read and parsed once;
//! [`Config::load_with_extension`] hands a caller its own tables, such as the
//! MCP server's `[mcp]`, from that same parse.

use crate::Result;
use crate::base_url::BaseUrl;
use crate::client::{DEFAULT_TIMEOUT, DEFAULT_TRANSFER_TIMEOUT};
use crate::env::{Env, SystemEnv, env_non_empty, invalid};
use crate::error::{ConfigError, Error};
use crate::redact::MASKED_VALUE;
use crate::{ExposeSecret, SecretString};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IntoDeserializer};
use std::fmt;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::time::Duration;

const ENV_BASE_URL: &str = "PROWLARR_BASE_URL";
const ENV_TIMEOUT_SECS: &str = "PROWLARR_HTTP_TIMEOUT_SECS";
const ENV_TRANSFER_TIMEOUT_SECS: &str = "PROWLARR_HTTP_TRANSFER_TIMEOUT_SECS";
const ENV_API_KEY: &str = "PROWLARR_API_KEY";
const ENV_API_KEY_FILE: &str = "PROWLARR_API_KEY_FILE";
const TOML_API_KEY_FILE: &str = "api_key_file";

/// Describes the values a timeout variable accepts.
const EXPECTED_SECONDS: &str = "a whole number of seconds, 1 or more";

/// Configures authentication, logging, and HTTP behavior for the API client.
#[derive(Debug, Clone)]
pub struct Config {
    /// Validated Prowlarr API base URL.
    pub base_url: BaseUrl,
    /// API key sent as the `X-Api-Key` header, or `None` when not configured.
    pub api_key: Option<SecretString>,
    /// Logging settings.
    pub log: LogConfig,
    /// HTTP transport timeouts.
    pub http: HttpConfig,
}

/// Selects the application log level.
#[derive(Debug, Clone)]
pub struct LogConfig {
    /// Level filter such as `trace`, `debug`, `info`, `warn`, or `error`.
    ///
    /// `None` when neither `PROWLARR_LOG_LEVEL` nor `[log] level` sets one;
    /// each binary chooses its own default.
    pub level: Option<String>,
}

/// Sets request deadlines for the HTTP client.
#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Deadline for a whole API request, from `[http] timeout_secs` or
    /// `PROWLARR_HTTP_TIMEOUT_SECS`. Defaults to 30 seconds.
    pub timeout: Duration,
    /// Deadline for a request that moves a large body, such as a backup
    /// download or upload, from `[http] transfer_timeout_secs` or
    /// `PROWLARR_HTTP_TRANSFER_TIMEOUT_SECS`. Defaults to 300 seconds.
    pub transfer_timeout: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: BaseUrl::default(),
            api_key: None,
            log: LogConfig { level: None },
            http: HttpConfig {
                timeout: DEFAULT_TIMEOUT,
                transfer_timeout: DEFAULT_TRANSFER_TIMEOUT,
            },
        }
    }
}

/// Explicit values that sit above every other layer, typically CLI flags.
///
/// A `Some` value wins over `PROWLARR_*` variables, `PROWLARR_*_FILE`
/// variables and `config.toml`. A winning `base_url` is the only base URL
/// parsed, and a winning `api_key` means no secret file is opened and the
/// `config.toml` API-key sources are not checked.
///
/// # Examples
///
/// ```
/// use prowlarr_core::env::MapEnv;
/// use prowlarr_core::{Config, ConfigOverrides, ExposeSecret, SecretString};
///
/// let overrides = ConfigOverrides {
///     base_url: Some("https://prowlarr.example.test".into()),
///     api_key: Some(SecretString::from("cli-key")),
/// };
/// let env = MapEnv::new()
///     .with("PROWLARR_BASE_URL", "not a url")
///     .with("PROWLARR_API_KEY_FILE", "/nonexistent/api-key");
/// let config = Config::load_with_env(None, &overrides, &env)?;
///
/// assert_eq!(config.base_url.as_str(), "https://prowlarr.example.test/");
/// assert_eq!(
///     config.api_key.as_ref().map(|key| key.expose_secret()),
///     Some("cli-key")
/// );
/// # Ok::<(), prowlarr_core::Error>(())
/// ```
#[derive(Default, Clone)]
pub struct ConfigOverrides {
    /// Overrides the Prowlarr API base URL.
    pub base_url: Option<String>,
    /// Overrides the API key sent in the `X-Api-Key` header.
    pub api_key: Option<SecretString>,
}

/// Shows a usable base URL as it is parsed, without its query, and masks any
/// other: either can hold a password.
impl fmt::Debug for ConfigOverrides {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let base_url = self.base_url.as_deref().map(|raw| {
            BaseUrl::parse(raw).map_or_else(|_| MASKED_VALUE.to_string(), |url| url.to_string())
        });
        formatter
            .debug_struct("ConfigOverrides")
            .field("base_url", &base_url)
            .field("api_key", &self.api_key)
            .finish()
    }
}

/// On-disk TOML shape. All fields optional; missing fields use defaults.
#[derive(Debug, Default, Deserialize)]
struct ConfigFile {
    base_url: Option<String>,
    api_key: Option<String>,
    api_key_file: Option<String>,
    #[serde(default)]
    log: LogFile,
    #[serde(default)]
    http: HttpFile,
}

#[derive(Debug, Default, Deserialize)]
struct LogFile {
    level: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct HttpFile {
    timeout_secs: Option<NonZeroU64>,
    transfer_timeout_secs: Option<NonZeroU64>,
}

/// Extension type for loaders that read no tables beyond core's own.
#[derive(Debug, Default, Deserialize)]
struct NoExtension {}

impl Config {
    /// Loads a configuration file, the process environment and `overrides`.
    ///
    /// If `path` is `None`, the loader checks `PROWLARR_CONFIG` and then the
    /// platform configuration directory. A file named by `path` or
    /// `PROWLARR_CONFIG` must exist. A missing platform default file is not an
    /// error; defaults and environment variables are still applied.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the file named by `path` or
    /// `PROWLARR_CONFIG` does not exist, when an existing configuration file
    /// cannot be read ([`ConfigError::FileUnreadable`]), when TOML is invalid, when both TOML
    /// API-key sources are set and no higher layer supplies the key, when the
    /// winning secret file cannot be read
    /// ([`ConfigError::SecretFile`]), when the winning API key is blank
    /// ([`ConfigError::EmptyApiKey`]), when the winning base URL is invalid,
    /// or when a `PROWLARR_*` variable is set to a malformed value.
    pub fn load(path: Option<&Path>, overrides: &ConfigOverrides) -> Result<Self> {
        Self::load_with_env(path, overrides, &SystemEnv)
    }

    /// Loads configuration using an explicit environment-variable source.
    ///
    /// This has the same precedence and missing-file behavior as [`Self::load`].
    /// Without a `path` or `PROWLARR_CONFIG` in `env` it still reads the
    /// platform default file, so name a file for a load that does not depend
    /// on the machine it runs on.
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::env::MapEnv;
    /// use prowlarr_core::{Config, ConfigOverrides, ExposeSecret};
    ///
    /// let file = tempfile::NamedTempFile::new()?;
    /// std::fs::write(file.path(), "base_url = \"http://localhost:9696\"\n")?;
    /// let env = MapEnv::new()
    ///     .with("PROWLARR_BASE_URL", "https://prowlarr.example.test")
    ///     .with("PROWLARR_API_KEY", "test-key");
    /// let config = Config::load_with_env(Some(file.path()), &ConfigOverrides::default(), &env)?;
    ///
    /// assert_eq!(config.base_url.as_str(), "https://prowlarr.example.test/");
    /// assert_eq!(
    ///     config.api_key.as_ref().map(|key| key.expose_secret()),
    ///     Some("test-key")
    /// );
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when the file named by `path` or
    /// `PROWLARR_CONFIG` does not exist, when an existing configuration file
    /// cannot be read ([`ConfigError::FileUnreadable`]), when TOML is invalid, when both TOML
    /// API-key sources are set and no higher layer supplies the key, when the
    /// winning secret file cannot be read
    /// ([`ConfigError::SecretFile`]), when the winning API key is blank
    /// ([`ConfigError::EmptyApiKey`]), when the winning base URL is invalid,
    /// or when a `PROWLARR_*` variable is set to a malformed value.
    pub fn load_with_env(
        path: Option<&Path>,
        overrides: &ConfigOverrides,
        env: &impl Env,
    ) -> Result<Self> {
        Self::load_with_extension::<NoExtension>(path, overrides, env).map(|(config, _)| config)
    }

    /// Loads configuration and the caller's extension tables from one parse.
    ///
    /// Reads and parses the configuration file once, then deserializes both
    /// core's fields and `X` from that parse. `X` sees the whole document, so
    /// a type such as `struct Extension { #[serde(default)] mcp: McpConfig }`
    /// picks out its own table. When no file applies, `X` is
    /// [`Default::default`]. Precedence and missing-file behavior match
    /// [`Self::load_with_env`].
    ///
    /// # Examples
    ///
    /// ```
    /// use prowlarr_core::env::MapEnv;
    /// use prowlarr_core::{Config, ConfigOverrides};
    ///
    /// #[derive(Default, serde::Deserialize)]
    /// struct Extension {
    ///     #[serde(default)]
    ///     tool: ToolTable,
    /// }
    /// #[derive(Default, serde::Deserialize)]
    /// struct ToolTable {
    ///     #[serde(default)]
    ///     limit: u32,
    /// }
    ///
    /// let file = tempfile::NamedTempFile::new()?;
    /// std::fs::write(file.path(), "base_url = \"http://h:9696\"\n[tool]\nlimit = 7\n")?;
    /// let (config, extension) = Config::load_with_extension::<Extension>(
    ///     Some(file.path()),
    ///     &ConfigOverrides::default(),
    ///     &MapEnv::new(),
    /// )?;
    ///
    /// assert_eq!(config.base_url.as_str(), "http://h:9696/");
    /// assert_eq!(extension.tool.limit, 7);
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::load_with_env`]. A value in the file
    /// that does not fit `X` is a [`ConfigError::Parse`] with its position.
    pub fn load_with_extension<X>(
        path: Option<&Path>,
        overrides: &ConfigOverrides,
        env: &impl Env,
    ) -> Result<(Self, X)>
    where
        X: DeserializeOwned + Default,
    {
        Self::load_with_extension_from(path, overrides, env, |path| std::fs::read_to_string(path))
    }

    /// Like [`Self::load_with_extension`], but reads the configuration file
    /// through `read` instead of the filesystem.
    ///
    /// `read` is called at most once, with the resolved configuration path,
    /// and never when no file applies. Only the configuration file goes
    /// through it; a secret file named by `api_key_file` or
    /// `PROWLARR_API_KEY_FILE` is still read from the filesystem. This is the
    /// seam a caller uses to prove its own load reads the file once.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    /// use prowlarr_core::env::MapEnv;
    /// use prowlarr_core::{Config, ConfigOverrides};
    /// use serde::de::IgnoredAny;
    ///
    /// let mut reads = 0;
    /// let (config, _) = Config::load_with_extension_from::<IgnoredAny>(
    ///     Some(Path::new("/counted/config.toml")),
    ///     &ConfigOverrides::default(),
    ///     &MapEnv::new(),
    ///     |_| {
    ///         reads += 1;
    ///         Ok("base_url = \"http://h:9696\"\n".to_string())
    ///     },
    /// )?;
    ///
    /// assert_eq!(reads, 1);
    /// assert_eq!(config.base_url.as_str(), "http://h:9696/");
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::load_with_extension`]; an error from
    /// `read` is handled as a filesystem read error would be.
    pub fn load_with_extension_from<X>(
        path: Option<&Path>,
        overrides: &ConfigOverrides,
        env: &impl Env,
        read: impl FnOnce(&Path) -> std::io::Result<String>,
    ) -> Result<(Self, X)>
    where
        X: DeserializeOwned + Default,
    {
        Self::load_from(Self::config_source(path, env)?, overrides, env, read)
    }

    /// Builds the configuration from `source`, reading it through `read`.
    fn load_from<X>(
        source: Option<ConfigSource>,
        overrides: &ConfigOverrides,
        env: &impl Env,
        read: impl FnOnce(&Path) -> std::io::Result<String>,
    ) -> Result<(Self, X)>
    where
        X: DeserializeOwned + Default,
    {
        let (file, extension) = read_config_file(source, read)?;

        let base_url = if let Some(raw) = &overrides.base_url {
            BaseUrl::parse(raw).map_err(Error::Config)?
        } else if let Some(raw) = env_non_empty(env, ENV_BASE_URL).map_err(Error::Config)? {
            BaseUrl::parse(&raw).map_err(|reason| {
                Error::Config(ConfigError::InvalidEnvBaseUrl {
                    var: ENV_BASE_URL,
                    reason: Box::new(reason),
                })
            })?
        } else {
            match file.base_url {
                Some(raw) => BaseUrl::parse(&raw).map_err(Error::Config)?,
                None => BaseUrl::default(),
            }
        };
        let mut config = Config {
            base_url,
            ..Config::default()
        };
        config.log.level = file.log.level;
        if let Some(v) = file.http.timeout_secs {
            config.http.timeout = Duration::from_secs(v.get());
        }
        if let Some(v) = file.http.transfer_timeout_secs {
            config.http.transfer_timeout = Duration::from_secs(v.get());
        }

        config.api_key = Self::resolve_api_key(
            overrides.api_key.as_ref(),
            file.api_key,
            file.api_key_file,
            env,
        )?;

        if let Some(v) = env_non_empty(env, "PROWLARR_LOG_LEVEL").map_err(Error::Config)? {
            config.log.level = Some(v);
        }
        if let Some(v) = env_seconds(env, ENV_TIMEOUT_SECS)? {
            config.http.timeout = v;
        }
        if let Some(v) = env_seconds(env, ENV_TRANSFER_TIMEOUT_SECS)? {
            config.http.transfer_timeout = v;
        }

        Ok((config, extension))
    }

    /// Resolves the API key from the first layer that sets one, opening only
    /// that layer's secret file.
    fn resolve_api_key(
        override_value: Option<&SecretString>,
        file_value: Option<String>,
        file_path: Option<String>,
        env: &impl Env,
    ) -> Result<Option<SecretString>> {
        if let Some(key) = override_value {
            return non_blank(key.clone()).map(Some);
        }
        if let Some(v) = env_non_empty(env, ENV_API_KEY).map_err(Error::Config)? {
            return non_blank(SecretString::from(v)).map(Some);
        }
        if let Some(p) = env_non_empty(env, ENV_API_KEY_FILE).map_err(Error::Config)? {
            return read_secret_file(ENV_API_KEY_FILE, &p).map(Some);
        }
        match (file_value, file_path) {
            (Some(_), Some(_)) => Err(Error::Config(ConfigError::ApiKeySourceConflict)),
            (Some(v), None) => non_blank(SecretString::from(v)).map(Some),
            (None, Some(p)) => read_secret_file(TOML_API_KEY_FILE, &p).map(Some),
            (None, None) => Ok(None),
        }
    }

    /// Resolves the configuration path from an argument, environment, or platform default.
    ///
    /// Precedence is an explicit `path`, `PROWLARR_CONFIG`, then
    /// `<platform-config-directory>/prowlarr/config.toml` when that file
    /// exists, otherwise `~/.config/prowlarr/config.toml`. Returns `None` only
    /// when no explicit path is supplied and neither directory is known.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] when `PROWLARR_CONFIG` cannot be read as text.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::path::Path;
    /// use prowlarr_core::Config;
    /// use prowlarr_core::env::MapEnv;
    ///
    /// let env = MapEnv::new().with("PROWLARR_CONFIG", "/run/prowlarr.toml");
    /// assert_eq!(
    ///     Config::resolve_config_path(None, &env)?.as_deref(),
    ///     Some(Path::new("/run/prowlarr.toml"))
    /// );
    /// # Ok::<(), prowlarr_core::Error>(())
    /// ```
    pub fn resolve_config_path(path: Option<&Path>, env: &impl Env) -> Result<Option<PathBuf>> {
        let source = Self::config_source(path, env)?;
        Ok(source.map(|source| match source {
            ConfigSource::Explicit(p) | ConfigSource::Default(p) => p,
        }))
    }

    /// Resolves the configuration path and records whether it was given explicitly.
    fn config_source(path: Option<&Path>, env: &impl Env) -> Result<Option<ConfigSource>> {
        if let Some(p) = path {
            return Ok(Some(ConfigSource::Explicit(p.to_path_buf())));
        }
        if let Some(p) = env_non_empty(env, "PROWLARR_CONFIG").map_err(Error::Config)? {
            return Ok(Some(ConfigSource::Explicit(PathBuf::from(p))));
        }
        Ok(default_config_path(dirs::config_dir(), dirs::home_dir()).map(ConfigSource::Default))
    }
}

/// Returns the timeout in `key`, if set. Zero is refused, because it would
/// time out every request.
fn env_seconds(env: &impl Env, key: &str) -> Result<Option<Duration>> {
    env_non_empty(env, key)
        .map_err(Error::Config)?
        .map(|value| {
            value
                .parse::<NonZeroU64>()
                .map(|seconds| Duration::from_secs(seconds.get()))
                .map_err(|_parse_error| Error::Config(invalid(key, EXPECTED_SECONDS)))
        })
        .transpose()
}

/// Chooses the default configuration file from the platform and home directories.
///
/// Returns `config_dir/prowlarr/config.toml` when that file exists, and
/// otherwise `home_dir/.config/prowlarr/config.toml` whether or not it exists.
fn default_config_path(config_dir: Option<PathBuf>, home_dir: Option<PathBuf>) -> Option<PathBuf> {
    let platform_path = config_dir.map(|dir| dir.join("prowlarr").join("config.toml"));
    match platform_path {
        Some(p) if p.exists() => Some(p),
        _ => home_dir.map(|dir| dir.join(".config").join("prowlarr").join("config.toml")),
    }
}

/// Identifies the configuration file to read and whether it must exist.
enum ConfigSource {
    /// Path from the `path` argument or `PROWLARR_CONFIG`; it must exist.
    Explicit(PathBuf),
    /// Platform default path; a missing file means defaults apply.
    Default(PathBuf),
}

/// Reads and parses the configuration file, if any, into core's fields and `X`.
///
/// The file is read once through `read` and parsed once; both values are
/// deserialized from that parse so their errors keep line and column.
fn read_config_file<X>(
    source: Option<ConfigSource>,
    read: impl FnOnce(&Path) -> std::io::Result<String>,
) -> Result<(ConfigFile, X)>
where
    X: DeserializeOwned + Default,
{
    let unreadable = |path: &Path, error: &std::io::Error| {
        Error::Config(ConfigError::FileUnreadable {
            path: path.to_path_buf(),
            kind: error.kind(),
        })
    };
    let (path, text) = match source {
        Some(ConfigSource::Explicit(p)) => match read(&p) {
            Ok(text) => (p, text),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return Err(Error::Config(ConfigError::FileNotFound(p)));
            }
            Err(e) => return Err(unreadable(&p, &e)),
        },
        Some(ConfigSource::Default(p)) if p.exists() => {
            let text = read(&p).map_err(|e| unreadable(&p, &e))?;
            (p, text)
        }
        Some(ConfigSource::Default(_)) | None => {
            return Ok((ConfigFile::default(), X::default()));
        }
    };
    let parse_error = |e: &toml::de::Error| {
        let TomlErrorParts {
            line,
            column,
            message,
        } = describe_toml_error(&text, e);
        Error::Config(ConfigError::Parse {
            path: path.clone(),
            line,
            column,
            message,
        })
    };
    let document = toml::de::DeTable::parse(&text).map_err(|e| parse_error(&e))?;
    let file = ConfigFile::deserialize(document.clone().into_deserializer())
        .map_err(|e| parse_error(&e))?;
    let extension = X::deserialize(document.into_deserializer()).map_err(|e| parse_error(&e))?;
    Ok((file, extension))
}

/// Locates and describes a TOML parse error without quoting the source line.
struct TomlErrorParts {
    /// One-based line of the error, or zero when the error has no span.
    line: usize,
    /// One-based column of the error, or zero when the error has no span.
    column: usize,
    /// Parser message with the values it quotes masked.
    message: String,
}

/// Splits a TOML parse error into its line, column, and masked message.
///
/// Uses [`toml::de::Error::message`] and [`toml::de::Error::span`] rather than
/// `Display`, because `Display` quotes the offending source line, and a config
/// line can hold the API key. Line and column are 1-based and computed over
/// `text`; when the error has no span, both are zero.
///
/// The message itself still quotes the offending value for serde type and
/// value errors (``invalid type: integer `123456`, expected a string``), so a
/// secret written with the wrong type would leak through it. Every `"..."` and
/// `` `...` `` span before the last `, expected ` is therefore masked as
/// `********`, keeping the delimiters; an unterminated delimiter masks to the
/// end. What follows `, expected ` is the parser's own text and stays.
fn describe_toml_error(text: &str, error: &toml::de::Error) -> TomlErrorParts {
    let message = mask_quoted_values(error.message());
    let Some(span) = error.span() else {
        return TomlErrorParts {
            line: 0,
            column: 0,
            message,
        };
    };
    let before = text.get(..span.start).unwrap_or(text);
    // `split` yields one more piece than there are newlines, so the count is
    // already the 1-based line number.
    let line = before.split('\n').count();
    let current_line = before.rsplit('\n').next().unwrap_or(before);
    let column = current_line.chars().count().saturating_add(1);
    TomlErrorParts {
        line,
        column,
        message,
    }
}

/// Replaces the content of every `"..."` and `` `...` `` span with `********`.
///
/// Serde quotes string values with `Debug`, so a `"` inside a `"..."` span is
/// escaped as `\"`; a backslash there skips the next character instead of
/// letting an embedded quote end the span early.
///
/// The text after the last `, expected ` is kept, unless that separator is
/// itself inside a quoted value.
fn mask_quoted_values(message: &str) -> String {
    if let Some((value, expected)) = message.rsplit_once(", expected ")
        && let (masked, true) = mask_spans(value)
    {
        return format!("{masked}, expected {expected}");
    }
    mask_spans(message).0
}

/// Masks every quoted span of `message` and reports whether the last one is
/// closed.
fn mask_spans(message: &str) -> (String, bool) {
    let mut masked = String::with_capacity(message.len());
    let mut open: Option<char> = None;
    let mut escaped = false;
    for c in message.chars() {
        match open {
            None => {
                masked.push(c);
                if c == '"' || c == '`' {
                    masked.push_str("********");
                    open = Some(c);
                }
            }
            Some(_) if escaped => escaped = false,
            Some('"') if c == '\\' => escaped = true,
            Some(delimiter) if c == delimiter => {
                masked.push(c);
                open = None;
            }
            Some(_) => {}
        }
    }
    (masked, open.is_none())
}

/// Reads the API key from the secret file at `path`, named by `var`, and
/// removes surrounding whitespace.
fn read_secret_file(var: &'static str, path: &str) -> Result<SecretString> {
    let raw = std::fs::read_to_string(path).map_err(|error| {
        Error::Config(ConfigError::SecretFile {
            var,
            path: PathBuf::from(path),
            kind: error.kind(),
        })
    })?;
    // Some editors start a text file with a byte order mark.
    let key = raw.strip_prefix('\u{feff}').unwrap_or(&raw).trim();
    non_blank(SecretString::from(key.to_string()))
}

/// Rejects a winning API key that is blank, so it never falls through to a
/// lower layer.
fn non_blank(key: SecretString) -> Result<SecretString> {
    if key.expose_secret().trim().is_empty() {
        Err(Error::Config(ConfigError::EmptyApiKey))
    } else {
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::MapEnv;

    #[test]
    fn default_base_url_uses_prowlarr_port() {
        assert_eq!(
            Config::default().base_url.as_str(),
            "http://localhost:9696/"
        );
    }

    fn overrides(base_url: Option<&str>, api_key: Option<&str>) -> ConfigOverrides {
        ConfigOverrides {
            base_url: base_url.map(str::to_string),
            api_key: api_key.map(SecretString::from),
        }
    }

    fn key(config: &Config) -> Option<&str> {
        config.api_key.as_ref().map(ExposeSecret::expose_secret)
    }

    /// Writes `text` as a config file and loads it with `overrides` and `env`.
    fn load_file(text: &str, overrides: &ConfigOverrides, env: &MapEnv) -> Result<Config> {
        let file = tempfile::NamedTempFile::new()?;
        std::fs::write(file.path(), text)?;
        Config::load_with_env(Some(file.path()), overrides, env)
    }

    /// Loads `overrides` and `env` alone, so the configuration file of
    /// whoever runs the tests is never read.
    fn load_without_file(overrides: &ConfigOverrides, env: &MapEnv) -> Result<Config> {
        Config::load_from::<NoExtension>(None, overrides, env, |path| {
            Err(std::io::Error::other(format!("read {}", path.display())))
        })
        .map(|(config, _)| config)
    }

    const TOML_BOTH_KEY_SOURCES: &str =
        "api_key = \"from-toml\"\napi_key_file = \"/nonexistent/api-key\"\n";

    #[test]
    fn overrides_debug_hides_the_password_and_the_key() {
        for base_url in [
            "http://bob:sentinel-pass@h:9696",
            "ftp://bob:sentinel-pass@h",
            "bob:sentinel-pass@h:9696",
            "//bob:sentinel-pass@h",
            "http://bob:sentinel/pass@h",
            "http://h:9696/?apikey=sentinel",
        ] {
            let debug = format!("{:?}", overrides(Some(base_url), Some("sentinel-key")));
            assert!(!debug.contains("sentinel"), "{debug}");
        }
        let debug = format!("{:?}", overrides(Some("http://h:9696/prowlarr"), None));
        assert!(debug.contains("http://h:9696/prowlarr"), "{debug}");
    }

    #[test]
    fn api_key_override_never_opens_the_env_secret_file() {
        let env = MapEnv::new().with("PROWLARR_API_KEY_FILE", "/nonexistent/api-key");
        let config = load_without_file(&overrides(None, Some("cli-key")), &env).unwrap();
        assert_eq!(key(&config), Some("cli-key"));
    }

    #[test]
    fn base_url_override_never_parses_the_env_value() {
        let env = MapEnv::new().with(ENV_BASE_URL, "not a url");
        let config = load_without_file(
            &overrides(Some("https://cli.example.test/root"), None),
            &env,
        )
        .unwrap();
        assert_eq!(config.base_url.as_str(), "https://cli.example.test/root/");
    }

    #[test]
    fn invalid_base_url_override_is_a_base_url_error() {
        for (url, expected) in [
            ("not a url", "InvalidBaseUrl"),
            ("ftp://cli.example.test", "BaseUrlNotHttp"),
            ("http://user:pass@cli.example.test", "BaseUrlHasUserInfo"),
        ] {
            let err = load_without_file(&overrides(Some(url), None), &MapEnv::new()).unwrap_err();
            assert!(
                format!("{err:?}").contains(expected),
                "{url}: unexpected error {err:?}"
            );
        }
    }

    #[test]
    fn api_key_override_skips_the_toml_source_conflict() {
        let config = load_file(
            TOML_BOTH_KEY_SOURCES,
            &overrides(None, Some("cli-key")),
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(key(&config), Some("cli-key"));
    }

    #[test]
    fn toml_value_and_file_conflict_errors_without_a_higher_layer() {
        let err = load_file(
            TOML_BOTH_KEY_SOURCES,
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::ApiKeySourceConflict)),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn env_api_key_never_opens_the_env_secret_file() {
        let env = MapEnv::new()
            .with("PROWLARR_API_KEY", "from-env")
            .with("PROWLARR_API_KEY_FILE", "/nonexistent/api-key");
        let config = load_without_file(&ConfigOverrides::default(), &env).unwrap();
        assert_eq!(key(&config), Some("from-env"));
    }

    #[test]
    fn env_api_key_beats_the_toml_value() {
        let env = MapEnv::new().with("PROWLARR_API_KEY", "from-env");
        let config = load_file(
            "api_key = \"from-toml\"\n",
            &ConfigOverrides::default(),
            &env,
        )
        .unwrap();
        assert_eq!(key(&config), Some("from-env"));
    }

    #[test]
    fn empty_env_api_key_is_unset() {
        let env = MapEnv::new().with("PROWLARR_API_KEY", "");
        let config = load_file(
            "api_key = \"from-toml\"\n",
            &ConfigOverrides::default(),
            &env,
        )
        .unwrap();
        assert_eq!(key(&config), Some("from-toml"));
    }

    #[test]
    fn whitespace_only_api_key_override_is_empty_api_key() {
        let env = MapEnv::new().with("PROWLARR_API_KEY", "from-env");
        let err = load_without_file(&overrides(None, Some(" \t ")), &env).unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::EmptyApiKey)),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn whitespace_only_winning_secret_file_is_empty_api_key() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), " \n\n").unwrap();
        let env = MapEnv::new().with("PROWLARR_API_KEY_FILE", file.path().to_str().unwrap());
        let err = load_file(
            "api_key = \"from-toml\"\n",
            &ConfigOverrides::default(),
            &env,
        )
        .unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::EmptyApiKey)),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn missing_winning_env_secret_file_names_the_variable_and_path() {
        let env = MapEnv::new().with("PROWLARR_API_KEY_FILE", "/nonexistent/api-key");
        let err = load_without_file(&ConfigOverrides::default(), &env).unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::SecretFile {
                    var: "PROWLARR_API_KEY_FILE",
                    ref path,
                    kind: std::io::ErrorKind::NotFound,
                }) if path == Path::new("/nonexistent/api-key")
            ),
            "unexpected error: {err:?}"
        );
        assert_eq!(
            err.to_string(),
            format!(
                "configuration error: cannot read PROWLARR_API_KEY_FILE file /nonexistent/api-key: {}",
                std::io::ErrorKind::NotFound
            )
        );
    }

    #[test]
    fn missing_winning_toml_secret_file_names_the_key_and_path() {
        let err = load_file(
            "api_key_file = \"/nonexistent/api-key\"\n",
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::SecretFile {
                    var: "api_key_file",
                    ref path,
                    kind: std::io::ErrorKind::NotFound,
                }) if path == Path::new("/nonexistent/api-key")
            ),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn toml_parse_error_does_not_echo_the_line() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            file.path(),
            "base_url = \"http://x\"\napi_key = \"SENTINEL\" junk\n",
        )
        .unwrap();

        let err = Config::load_with_env(
            Some(file.path()),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::Parse { line: 2, .. })),
            "unexpected error: {err:?}"
        );
        let text = err.to_string();
        assert!(
            text.contains("line 2"),
            "error should name the line: {text}"
        );
        assert!(!text.contains("SENTINEL"), "error echoed the line: {text}");
    }

    #[test]
    fn describe_toml_error_reports_line_and_column_from_the_span() {
        let text = "base_url = \"http://x\"\napi_key = \"k\" junk\n";
        let err = toml::from_str::<ConfigFile>(text).unwrap_err();
        let span = err.span().expect("parse errors carry a span");
        // The span starts past the first line, so the column is counted
        // from the second line's start, not the file's.
        assert!(span.start > text.find('\n').unwrap());

        let described = describe_toml_error(text, &err);
        assert_eq!((described.line, described.column), (2, 15));
        assert_eq!(described.message, mask_quoted_values(err.message()));
    }

    #[test]
    fn describe_toml_error_without_a_span_is_the_message_alone() {
        let err = <toml::de::Error as serde::de::Error>::custom("boom");
        assert_eq!(err.span(), None);
        let described = describe_toml_error("api_key = \"k\"", &err);
        assert_eq!((described.line, described.column), (0, 0));
        assert_eq!(described.message, "boom");
    }

    #[test]
    fn mask_quoted_values_masks_both_delimiters_and_an_unterminated_one() {
        assert_eq!(
            mask_quoted_values(r#"invalid type: string "SENTINEL", expected u16"#),
            r#"invalid type: string "********", expected u16"#
        );
        assert_eq!(
            mask_quoted_values("invalid type: integer `123456`, expected a string"),
            "invalid type: integer `********`, expected a string"
        );
        assert_eq!(
            mask_quoted_values(r#"invalid type: string "ab\"cd", expected u16"#),
            r#"invalid type: string "********", expected u16"#
        );
        assert_eq!(
            mask_quoted_values("unknown variant `SENTINEL`, expected `auto` or `off`"),
            "unknown variant `********`, expected `auto` or `off`"
        );
        assert_eq!(
            mask_quoted_values(r#"invalid type: string "a, expected SENTINEL", expected u16"#),
            r#"invalid type: string "********", expected u16"#
        );
        assert_eq!(
            mask_quoted_values(r#"bad string "a, expected SENTINEL""#),
            r#"bad string "********""#
        );
        assert_eq!(
            mask_quoted_values("invalid value: `secret, expected"),
            "invalid value: `********"
        );
    }

    #[test]
    fn log_level_is_unset_without_env_or_file_setting() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let config = Config::load_with_env(
            Some(file.path()),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(config.log.level, None);
    }

    #[test]
    fn prowlarr_log_level_env_overrides_file_value() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "[log]\nlevel = \"warn\"\n").unwrap();

        let from_file = Config::load_with_env(
            Some(file.path()),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(from_file.log.level.as_deref(), Some("warn"));

        let env = MapEnv::new().with("PROWLARR_LOG_LEVEL", "debug");
        let from_env =
            Config::load_with_env(Some(file.path()), &ConfigOverrides::default(), &env).unwrap();
        assert_eq!(from_env.log.level.as_deref(), Some("debug"));
    }

    #[test]
    fn prowlarr_base_url_env_overrides_default() {
        let env = MapEnv::new().with("PROWLARR_BASE_URL", "https://api.example.test");
        let config = load_without_file(&ConfigOverrides::default(), &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://api.example.test/");
    }

    #[test]
    fn missing_config_path_argument_errors_with_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.toml");

        let err =
            Config::load_with_env(Some(&missing), &ConfigOverrides::default(), &MapEnv::new())
                .unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::FileNotFound(ref path)) if *path == missing),
            "unexpected error: {err:?}"
        );
        assert!(
            err.to_string().contains(&missing.display().to_string()),
            "error should name the path: {err}"
        );
    }

    #[test]
    fn missing_prowlarr_config_env_path_errors_with_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.toml");
        let env = MapEnv::new().with("PROWLARR_CONFIG", missing.to_str().unwrap());

        let err = Config::load_with_env(None, &ConfigOverrides::default(), &env).unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::FileNotFound(ref path)) if *path == missing),
            "unexpected error: {err:?}"
        );
        assert!(
            err.to_string().contains(&missing.display().to_string()),
            "error should name the path: {err}"
        );
    }

    #[test]
    fn config_path_argument_through_a_file_errors_with_the_path() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let missing = file.path().join("config.toml");

        let err =
            Config::load_with_env(Some(&missing), &ConfigOverrides::default(), &MapEnv::new())
                .unwrap_err();
        assert!(
            matches!(err, Error::Config(ConfigError::FileNotFound(ref path)) if *path == missing),
            "unexpected error: {err:?}"
        );
        assert!(
            err.to_string().contains(&missing.display().to_string()),
            "error should name the path: {err}"
        );
    }

    #[test]
    fn an_unreadable_config_file_is_named() {
        let dir = tempfile::tempdir().unwrap();
        for source in [ConfigSource::Explicit, ConfigSource::Default] {
            let error = Config::load_from::<NoExtension>(
                Some(source(dir.path().to_path_buf())),
                &ConfigOverrides::default(),
                &MapEnv::new(),
                |_| Err(std::io::ErrorKind::PermissionDenied.into()),
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                format!(
                    "configuration error: cannot read config file {}: permission denied",
                    dir.path().display()
                )
            );
        }
    }

    #[test]
    fn missing_default_config_file_uses_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("prowlarr").join("config.toml");

        let (file, NoExtension {}) = read_config_file(Some(ConfigSource::Default(missing)), |_| {
            Err(std::io::Error::other("a missing default file is not read"))
        })
        .unwrap();
        assert!(file.base_url.is_none());
        assert!(file.api_key.is_none());
    }

    #[test]
    fn existing_config_path_argument_is_read() {
        use std::io::Write;

        let mut file = tempfile::NamedTempFile::new().unwrap();
        writeln!(file, "base_url = \"https://file.example.test\"").unwrap();

        let config = Config::load_with_env(
            Some(file.path()),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(config.base_url.as_str(), "https://file.example.test/");
    }

    #[test]
    fn default_config_path_prefers_an_existing_platform_file() {
        let config_dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();
        let platform = config_dir.path().join("prowlarr").join("config.toml");
        std::fs::create_dir_all(platform.parent().unwrap()).unwrap();
        std::fs::write(&platform, "").unwrap();

        assert_eq!(
            default_config_path(
                Some(config_dir.path().to_path_buf()),
                Some(home.path().to_path_buf())
            ),
            Some(platform)
        );
    }

    #[test]
    fn default_config_path_falls_back_to_home_without_a_platform_file() {
        let config_dir = tempfile::tempdir().unwrap();
        let home = tempfile::tempdir().unwrap();

        assert_eq!(
            default_config_path(
                Some(config_dir.path().to_path_buf()),
                Some(home.path().to_path_buf())
            ),
            Some(home.path().join(".config/prowlarr/config.toml"))
        );
    }

    #[test]
    fn default_config_path_without_either_directory_is_none() {
        assert_eq!(default_config_path(None, None), None);
    }

    #[test]
    fn api_key_file_is_read_and_trimmed() {
        use std::io::Write;

        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "  secret-key\n\n").unwrap();
        let path = file.path().to_str().unwrap().to_string();

        let env = MapEnv::new().with("PROWLARR_API_KEY_FILE", path);
        let config = load_without_file(&ConfigOverrides::default(), &env).unwrap();
        assert_eq!(key(&config), Some("secret-key"));
    }

    #[test]
    fn a_byte_order_mark_is_not_part_of_the_key_or_the_config() {
        let dir = tempfile::tempdir().unwrap();
        let key_file = dir.path().join("key");
        std::fs::write(&key_file, "\u{feff}secret-key\r\n").unwrap();
        let env = MapEnv::new().with("PROWLARR_API_KEY_FILE", key_file.to_str().unwrap());
        let config = load_without_file(&ConfigOverrides::default(), &env).unwrap();
        assert_eq!(key(&config), Some("secret-key"));

        let from_toml = load_file(
            "\u{feff}api_key = \"from-toml\"\n",
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(key(&from_toml), Some("from-toml"));
    }

    fn assert_invalid_env(err: &Error, name: &str) {
        assert!(
            matches!(err, Error::Config(ConfigError::InvalidEnv { var, .. }) if var == name),
            "unexpected error: {err:?}"
        );
        assert!(err.to_string().contains(name), "{err}");
    }

    #[test]
    fn malformed_timeout_env_is_a_typed_error_not_the_default() {
        for name in [
            "PROWLARR_HTTP_TIMEOUT_SECS",
            "PROWLARR_HTTP_TRANSFER_TIMEOUT_SECS",
        ] {
            for value in ["abc", "3O", "-1", "1.5", "0"] {
                let env = MapEnv::new().with(name, value);
                let err = load_without_file(&ConfigOverrides::default(), &env).unwrap_err();
                assert_invalid_env(&err, name);
                assert_eq!(
                    err.to_string(),
                    format!("configuration error: invalid {name}: expected {EXPECTED_SECONDS}")
                );
            }
        }
    }

    #[test]
    fn a_zero_timeout_in_the_file_is_a_located_error() {
        for key in ["timeout_secs", "transfer_timeout_secs"] {
            let err = load_file(
                &format!("[http]\n{key} = 0\n"),
                &ConfigOverrides::default(),
                &MapEnv::new(),
            )
            .unwrap_err();
            let text = err.to_string();
            assert!(text.contains("line 2, "), "{text}");
            assert!(text.ends_with("expected a nonzero u64"), "{text}");
        }
    }

    #[test]
    fn a_blank_key_from_env_or_file_is_empty_api_key() {
        let env = MapEnv::new().with(ENV_API_KEY, "  ");
        let from_env = load_without_file(&ConfigOverrides::default(), &env).unwrap_err();
        let from_file = load_file(
            "api_key = \"\"\n",
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap_err();
        for err in [from_env, from_file] {
            assert!(
                matches!(err, Error::Config(ConfigError::EmptyApiKey)),
                "unexpected error: {err:?}"
            );
        }
    }

    #[test]
    fn timeouts_default_to_thirty_seconds_and_five_minutes() {
        let config = load_without_file(&ConfigOverrides::default(), &MapEnv::new()).unwrap();
        assert_eq!(config.http.timeout, Duration::from_secs(30));
        assert_eq!(config.http.transfer_timeout, Duration::from_secs(300));
    }

    #[test]
    fn timeout_env_overrides_file_and_empty_env_falls_back_to_file() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(
            file.path(),
            "[http]\ntimeout_secs = 45\ntransfer_timeout_secs = 600\n",
        )
        .unwrap();

        let env = MapEnv::new()
            .with("PROWLARR_HTTP_TIMEOUT_SECS", "")
            .with("PROWLARR_HTTP_TRANSFER_TIMEOUT_SECS", "");
        let config =
            Config::load_with_env(Some(file.path()), &ConfigOverrides::default(), &env).unwrap();
        assert_eq!(config.http.timeout, Duration::from_secs(45));
        assert_eq!(config.http.transfer_timeout, Duration::from_secs(600));

        let explicit_env = MapEnv::new()
            .with("PROWLARR_HTTP_TIMEOUT_SECS", "7")
            .with("PROWLARR_HTTP_TRANSFER_TIMEOUT_SECS", "70");
        let explicit = Config::load_with_env(
            Some(file.path()),
            &ConfigOverrides::default(),
            &explicit_env,
        )
        .unwrap();
        assert_eq!(explicit.http.timeout, Duration::from_secs(7));
        assert_eq!(explicit.http.transfer_timeout, Duration::from_secs(70));
    }

    #[test]
    fn removed_timeout_env_names_have_no_effect() {
        let env = MapEnv::new()
            .with("PROWLARR_HTTP_REQUEST_TIMEOUT_SECS", "abc")
            .with("PROWLARR_HTTP_CONNECT_TIMEOUT_SECS", "abc");
        let config = load_without_file(&ConfigOverrides::default(), &env).unwrap();
        assert_eq!(config.http.timeout, Duration::from_secs(30));
    }

    #[test]
    fn malformed_base_url_env_names_the_variable_without_echoing_it() {
        for (value, reason) in [
            ("not a url", "relative URL without a base"),
            ("http://prowlarr.example.test:96960", "invalid port number"),
            ("ftp://prowlarr.example.test", "must be an HTTP(S) URL"),
            (
                "http://sentinel-user:sentinel-pass@prowlarr.example.test",
                "must not contain username or password",
            ),
            ("mailto:someone@example.test", "must be an HTTP(S) URL"),
        ] {
            let env = MapEnv::new().with(ENV_BASE_URL, value);
            let err = load_without_file(&ConfigOverrides::default(), &env).unwrap_err();
            let text = err.to_string();
            assert!(
                text.starts_with("configuration error: invalid PROWLARR_BASE_URL: "),
                "{text}"
            );
            assert!(text.contains(reason), "{text}");
            assert!(!format!("{err} {err:?}").contains("sentinel"), "{err:?}");
        }
    }

    #[test]
    fn file_base_url_with_bad_scheme_or_user_info_is_rejected_at_load() {
        for (url, expected) in [
            ("ftp://prowlarr.example.test", "BaseUrlNotHttp"),
            (
                "http://user:pass@prowlarr.example.test",
                "BaseUrlHasUserInfo",
            ),
            ("http://user@prowlarr.example.test", "BaseUrlHasUserInfo"),
        ] {
            let file = tempfile::NamedTempFile::new().unwrap();
            std::fs::write(file.path(), format!("base_url = \"{url}\"\n")).unwrap();
            let err = Config::load_with_env(
                Some(file.path()),
                &ConfigOverrides::default(),
                &MapEnv::new(),
            )
            .unwrap_err();
            assert!(
                format!("{err:?}").contains(expected),
                "{url}: unexpected error {err:?}"
            );
        }
    }

    #[test]
    fn base_url_is_normalised_at_load() {
        let env = MapEnv::new().with(ENV_BASE_URL, "https://h.example.test/root?q=1#frag");
        let config = load_without_file(&ConfigOverrides::default(), &env).unwrap();
        assert_eq!(config.base_url.as_str(), "https://h.example.test/root/");
        let slashed_env = MapEnv::new().with(ENV_BASE_URL, "http://h.example.test/root/");
        let slashed = load_without_file(&ConfigOverrides::default(), &slashed_env).unwrap();
        assert_eq!(slashed.base_url.as_str(), "http://h.example.test/root/");
    }

    #[derive(Debug, Default, Deserialize)]
    struct Extension {
        #[serde(default)]
        ext: ExtTable,
    }

    #[derive(Debug, Default, Deserialize)]
    #[serde(default)]
    struct ExtTable {
        limit: u32,
    }

    #[test]
    fn extension_comes_from_the_same_single_read_as_core() {
        let path = PathBuf::from("/counted/config.toml");
        let mut reads = 0;
        let (config, extension) = Config::load_from::<Extension>(
            Some(ConfigSource::Explicit(path.clone())),
            &ConfigOverrides::default(),
            &MapEnv::new(),
            |read_path| {
                reads += 1;
                assert_eq!(read_path, path);
                Ok("base_url = \"http://h:1\"\n[ext]\nlimit = 3\n".to_string())
            },
        )
        .unwrap();
        assert_eq!(reads, 1);
        assert_eq!(config.base_url.as_str(), "http://h:1/");
        assert_eq!(extension.ext.limit, 3);
    }

    #[test]
    fn extension_type_error_is_a_located_parse_error() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "[ext]\nlimit = \"SENTINEL\"\n").unwrap();
        let err = Config::load_with_extension::<Extension>(
            Some(file.path()),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                Error::Config(ConfigError::Parse { ref path, line: 2, .. }) if path == file.path()
            ),
            "unexpected error: {err:?}"
        );
        assert!(!err.to_string().contains("SENTINEL"), "{err}");
    }

    #[test]
    fn extension_defaults_without_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("config.toml");
        let (_, extension) = Config::load_from::<Extension>(
            Some(ConfigSource::Default(missing)),
            &ConfigOverrides::default(),
            &MapEnv::new(),
            |_| Err(std::io::Error::other("a missing default file is not read")),
        )
        .unwrap();
        assert_eq!(extension.ext.limit, 0);
    }
}
