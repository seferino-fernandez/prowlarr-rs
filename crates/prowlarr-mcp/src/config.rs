//! Server configuration: core client config + MCP-specific settings.
//!
//! [`ServerConfig`] embeds the core [`Config`] and adds an
//! [`McpConfig`] for the MCP server (tool-result limits and destructive-tool
//! confirmation). Both come from one read and one parse of `config.toml`,
//! through [`Config::load_with_extension_from`]: core fields at the top level, MCP
//! fields under `[mcp]`. Environment overrides use the `PROWLARR_MCP_*`
//! prefix; a set but malformed value is a typed
//! [`ConfigError::InvalidEnv`], as for core variables.

use prowlarr_core::env::{Env, SystemEnv, env_non_empty, env_non_empty_bool, env_non_empty_u64};
use prowlarr_core::error::ConfigError;
use prowlarr_core::{Config, ConfigOverrides};
use serde::Deserialize;
use std::path::Path;

const ENV_MCP_READ_ONLY: &str = "PROWLARR_MCP_READ_ONLY";
const ENV_MCP_CONFIRM_DESTRUCTIVE: &str = "PROWLARR_MCP_CONFIRM_DESTRUCTIVE";
const ENV_MCP_MAX_RESPONSE_BYTES: &str = "PROWLARR_MCP_MAX_RESPONSE_BYTES";

/// Describes the values [`ConfirmDestructive`] accepts from the environment.
const EXPECTED_CONFIRM_DESTRUCTIVE: &str = "auto, require or off (case-insensitive, trimmed)";

/// Default cap on serialized tool-result size: 64 KiB. A larger result crowds
/// an agent's context, so the agent is told to narrow the call instead.
const DEFAULT_MAX_RESPONSE_BYTES: usize = 65_536;

/// When destructive tools ask the client for confirmation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ConfirmDestructive {
    /// Confirm when the client can elicit, otherwise run.
    #[default]
    Auto,
    /// Confirm when the client can elicit, otherwise refuse.
    Require,
    /// Never confirm.
    Off,
}

impl ConfirmDestructive {
    /// Parses the environment spelling of a policy.
    fn from_env(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "require" => Some(Self::Require),
            "off" => Some(Self::Off),
            _ => None,
        }
    }
}

/// MCP-server-specific settings.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub(crate) struct McpConfig {
    /// Expose and execute only tools explicitly annotated as read-only.
    pub read_only: bool,
    /// When destructive tools ask the client for confirmation.
    pub confirm_destructive: ConfirmDestructive,
    /// Maximum exact serialized size (bytes) of a tool result. Results exceeding
    /// this are replaced with a bounded `response_too_large` tool error.
    /// Defaults to 64 KiB.
    pub max_response_bytes: usize,
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            read_only: false,
            confirm_destructive: ConfirmDestructive::default(),
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
        }
    }
}

/// Full server configuration.
#[derive(Debug, Clone, Default)]
pub(crate) struct ServerConfig {
    /// Upstream API client config.
    pub core: Config,
    /// MCP server settings.
    pub mcp: McpConfig,
}

/// The MCP extension of the config file: the `[mcp]` table, deserialized by
/// the core loader from the same parse as the core fields.
#[derive(Debug, Default, Deserialize)]
struct McpConfigFile {
    #[serde(default)]
    mcp: McpConfig,
}

impl ServerConfig {
    /// Loads core config + `[mcp]` from `path` (or default), then env overrides.
    ///
    /// `overrides` carries the command-line base URL and API key, which
    /// [`Config::load`] resolves above every other layer.
    ///
    /// Follows the missing-file rule of [`Config::load`]: a file named by
    /// `path` or `PROWLARR_CONFIG` must exist, while a missing platform default
    /// file means defaults apply.
    ///
    /// Reads environment variables from the real process environment via
    /// [`SystemEnv`]. For test injection, see [`ServerConfig::load_with_env`].
    ///
    /// # Errors
    ///
    /// Returns the [`prowlarr_core::Error`] of [`Config::load_with_extension`],
    /// and [`ConfigError::InvalidEnv`] when a `PROWLARR_MCP_*` variable is set
    /// to a malformed value.
    pub(crate) fn load(
        path: Option<&Path>,
        overrides: &ConfigOverrides,
    ) -> prowlarr_core::Result<Self> {
        Self::load_with_env(path, overrides, &SystemEnv)
    }

    /// Like [`ServerConfig::load`], but reads env vars from the given [`Env`].
    ///
    /// # Errors
    ///
    /// Returns the errors of [`ServerConfig::load`].
    pub(crate) fn load_with_env(
        path: Option<&Path>,
        overrides: &ConfigOverrides,
        env: &impl Env,
    ) -> prowlarr_core::Result<Self> {
        Self::load_from(path, overrides, env, |path| std::fs::read_to_string(path))
    }

    /// Like [`ServerConfig::load_with_env`], but reads the config file through
    /// `read`, via [`Config::load_with_extension_from`]. Tests count the reads.
    fn load_from(
        path: Option<&Path>,
        overrides: &ConfigOverrides,
        env: &impl Env,
        read: impl Fn(&Path) -> std::io::Result<String>,
    ) -> prowlarr_core::Result<Self> {
        let (core, file) =
            Config::load_with_extension_from::<McpConfigFile>(path, overrides, env, &read)?;
        let mut mcp = file.mcp;
        apply_mcp_env(&mut mcp, env).map_err(prowlarr_core::Error::Config)?;
        Ok(Self { core, mcp })
    }
}

fn apply_mcp_env(mcp: &mut McpConfig, env: &impl Env) -> Result<(), ConfigError> {
    if let Some(val) = env_non_empty_bool(env, ENV_MCP_READ_ONLY)? {
        mcp.read_only = val;
    }
    if let Some(val) = env_non_empty(env, ENV_MCP_CONFIRM_DESTRUCTIVE)? {
        mcp.confirm_destructive =
            ConfirmDestructive::from_env(&val).ok_or_else(|| ConfigError::InvalidEnv {
                var: ENV_MCP_CONFIRM_DESTRUCTIVE.to_string(),
                expected: EXPECTED_CONFIRM_DESTRUCTIVE,
            })?;
    }
    if let Some(val) = env_non_empty_u64(env, ENV_MCP_MAX_RESPONSE_BYTES)? {
        // Saturate rather than truncate on 32-bit targets: an absurdly large cap
        // becomes effectively unbounded.
        mcp.max_response_bytes = usize::try_from(val).unwrap_or(usize::MAX);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use prowlarr_core::env::{EXPECTED_BOOL, EXPECTED_U64, MapEnv};

    /// A config file holding `contents`, removed when dropped.
    fn config_file(contents: &str) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), contents).unwrap();
        file
    }

    fn assert_invalid_env(error: &prowlarr_core::Error, name: &str, expected: &str) {
        assert!(
            matches!(
                error,
                prowlarr_core::Error::Config(ConfigError::InvalidEnv { var, .. }) if var == name
            ),
            "unexpected error: {error:?}"
        );
        let text = error.to_string();
        assert!(text.contains(name), "{text}");
        assert!(text.contains(expected), "{text}");
    }

    #[test]
    fn read_only_precedence_and_cli_flag() {
        use crate::shared::{Args, apply_cli_overrides};
        use clap::Parser;

        let file = config_file("[mcp]\nread_only = true\n");
        let path = file.path();
        assert!(!ServerConfig::default().mcp.read_only);
        let from_file =
            ServerConfig::load_with_env(Some(path), &ConfigOverrides::default(), &MapEnv::new())
                .unwrap();
        assert!(from_file.mcp.read_only);
        let env = MapEnv::new().with(ENV_MCP_READ_ONLY, "false");
        let mut config =
            ServerConfig::load_with_env(Some(path), &ConfigOverrides::default(), &env).unwrap();
        assert!(!config.mcp.read_only);
        apply_cli_overrides(&mut config, &Args::parse_from(["prowlarr-mcp"]));
        assert!(!config.mcp.read_only);
        apply_cli_overrides(
            &mut config,
            &Args::parse_from(["prowlarr-mcp", "--read-only"]),
        );
        assert!(config.mcp.read_only);
    }

    #[test]
    fn read_only_env_spellings_and_invalid_value() {
        let file = config_file("");
        let path = file.path();
        for (value, expected) in [
            ("1", true),
            (" tRuE ", true),
            ("YES", true),
            ("on", true),
            ("0", false),
            (" FaLsE ", false),
            ("NO", false),
            ("off", false),
            ("", false),
        ] {
            let env = MapEnv::new().with(ENV_MCP_READ_ONLY, value);
            let config =
                ServerConfig::load_with_env(Some(path), &ConfigOverrides::default(), &env).unwrap();
            assert_eq!(config.mcp.read_only, expected, "{value:?}");
        }
        let env = MapEnv::new().with(ENV_MCP_READ_ONLY, "maybe");
        let error =
            ServerConfig::load_with_env(Some(path), &ConfigOverrides::default(), &env).unwrap_err();
        assert_invalid_env(&error, ENV_MCP_READ_ONLY, EXPECTED_BOOL);
        let text = error.to_string();
        assert!(text.contains("1/true/yes/on"), "{text}");
        assert!(text.contains("0/false/no/off"), "{text}");
    }

    #[test]
    fn malformed_confirm_destructive_env_is_a_typed_error_not_the_default() {
        for value in ["maybe", "true", "false", "1", "enabled"] {
            let env = MapEnv::new().with(ENV_MCP_CONFIRM_DESTRUCTIVE, value);
            let error = ServerConfig::load_with_env(
                Some(config_file("").path()),
                &ConfigOverrides::default(),
                &env,
            )
            .unwrap_err();
            assert_invalid_env(&error, ENV_MCP_CONFIRM_DESTRUCTIVE, "auto, require or off");
        }
    }

    #[test]
    fn confirm_destructive_env_spellings_parse() {
        for (value, expected) in [
            ("auto", ConfirmDestructive::Auto),
            ("require", ConfirmDestructive::Require),
            ("off", ConfirmDestructive::Off),
            (" Require ", ConfirmDestructive::Require),
        ] {
            let env = MapEnv::new().with(ENV_MCP_CONFIRM_DESTRUCTIVE, value);
            let config = ServerConfig::load_with_env(
                Some(config_file("").path()),
                &ConfigOverrides::default(),
                &env,
            )
            .unwrap();
            assert_eq!(config.mcp.confirm_destructive, expected, "{value:?}");
        }
    }

    #[test]
    fn confirm_destructive_toml_spellings_parse_and_others_are_located_errors() {
        for (value, expected) in [
            ("auto", ConfirmDestructive::Auto),
            ("require", ConfirmDestructive::Require),
            ("off", ConfirmDestructive::Off),
        ] {
            let config = load_text(&format!("[mcp]\nconfirm_destructive = \"{value}\"\n")).unwrap();
            assert_eq!(config.mcp.confirm_destructive, expected, "{value:?}");
        }
        for value in ["\"maybe\"", "true"] {
            let error = load_text(&format!("[mcp]\nconfirm_destructive = {value}\n")).unwrap_err();
            assert!(
                matches!(
                    error,
                    prowlarr_core::Error::Config(ConfigError::Parse { line: 2, .. })
                ),
                "{value}: {error:?}"
            );
        }
    }

    fn load_text(text: &str) -> prowlarr_core::Result<ServerConfig> {
        ServerConfig::load_from(
            Some(Path::new("/in-memory/config.toml")),
            &ConfigOverrides::default(),
            &MapEnv::new(),
            |_| Ok(text.to_string()),
        )
    }

    #[test]
    fn malformed_max_response_bytes_env_is_a_typed_error_not_the_default() {
        for value in ["1MiB", "-1", "4096.0"] {
            let env = MapEnv::new().with(ENV_MCP_MAX_RESPONSE_BYTES, value);
            let error = ServerConfig::load_with_env(
                Some(config_file("").path()),
                &ConfigOverrides::default(),
                &env,
            )
            .unwrap_err();
            assert_invalid_env(&error, ENV_MCP_MAX_RESPONSE_BYTES, EXPECTED_U64);
        }
    }

    #[test]
    fn mcp_table_is_read_through_the_shared_loader() {
        let file = config_file(
            "base_url = \"http://h.example.test:9696\"\n\
             [mcp]\nconfirm_destructive = \"off\"\nmax_response_bytes = 2048\n",
        );
        let config = ServerConfig::load_with_env(
            Some(file.path()),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap();
        assert_eq!(config.core.base_url.as_str(), "http://h.example.test:9696/");
        assert_eq!(config.mcp.confirm_destructive, ConfirmDestructive::Off);
        assert_eq!(config.mcp.max_response_bytes, 2048);
    }

    #[test]
    fn server_config_reads_the_config_file_exactly_once() {
        let path = Path::new("/counted/prowlarr-mcp/config.toml");
        let reads = std::cell::Cell::new(0);
        let config = ServerConfig::load_from(
            Some(path),
            &ConfigOverrides::default(),
            &MapEnv::new(),
            |read_path| {
                reads.set(reads.get() + 1);
                assert_eq!(read_path, path);
                Ok("base_url = \"http://h.example.test:9696\"\n\
                [mcp]\nmax_response_bytes = 2048\n"
                    .to_string())
            },
        )
        .unwrap();
        assert_eq!(reads.get(), 1, "the config file must be read exactly once");
        assert_eq!(config.core.base_url.as_str(), "http://h.example.test:9696/");
        assert_eq!(config.mcp.max_response_bytes, 2048);
    }

    #[test]
    fn missing_explicit_config_path_errors_with_the_path() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.toml");

        let err = ServerConfig::load_with_env(
            Some(&missing),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap_err();
        assert!(
            err.to_string().contains(&missing.display().to_string()),
            "error should name the path: {err}"
        );
    }

    #[test]
    fn toml_parse_error_does_not_echo_the_line() {
        let file = config_file("[mcp]\nmax_response_bytes = \"SENTINEL\"\n");
        let path = file.path();

        let result =
            ServerConfig::load_with_env(Some(path), &ConfigOverrides::default(), &MapEnv::new());
        let error = result.unwrap_err();
        assert!(
            matches!(
                error,
                prowlarr_core::Error::Config(ConfigError::Parse { path: ref at, line: 2, .. })
                    if *at == path
            ),
            "the [mcp] error should come from the shared core parse, with a position: {error:?}"
        );
        let text = error.to_string();
        assert!(!text.contains("SENTINEL"), "error echoed the line: {text}");
    }

    #[test]
    fn example_config_parses_to_the_documented_defaults() {
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config.toml.example");
        let (core, file) = Config::load_with_extension::<McpConfigFile>(
            Some(&example),
            &ConfigOverrides::default(),
            &MapEnv::new(),
        )
        .unwrap();

        assert_eq!(core.base_url.as_str(), "http://localhost:9696/");
        assert!(core.api_key.is_none());
        assert_eq!(core.log.level, None);
        assert_eq!(core.http.timeout, std::time::Duration::from_secs(30));
        assert_eq!(
            core.http.transfer_timeout,
            std::time::Duration::from_secs(300)
        );
        assert!(!file.mcp.read_only);
        assert_eq!(file.mcp.confirm_destructive, ConfirmDestructive::Auto);
        assert_eq!(file.mcp.max_response_bytes, 65_536);
    }

    #[test]
    fn max_response_bytes_defaults_to_64_kib() {
        let config = ServerConfig::default();
        assert_eq!(config.mcp.max_response_bytes, 65_536);
    }

    #[test]
    fn max_response_bytes_env_override_applies() {
        let env = MapEnv::new().with("PROWLARR_MCP_MAX_RESPONSE_BYTES", "4096");
        let config = ServerConfig::load_with_env(
            Some(config_file("").path()),
            &ConfigOverrides::default(),
            &env,
        )
        .unwrap();
        assert_eq!(config.mcp.max_response_bytes, 4096);
    }

    #[test]
    fn confirm_destructive_defaults_to_auto() {
        assert_eq!(
            ServerConfig::default().mcp.confirm_destructive,
            ConfirmDestructive::Auto
        );
    }
}
