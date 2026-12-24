//! Command-line arguments and shared startup helpers for `prowlarr-mcp`.

use clap::{Parser, Subcommand};
use clap_verbosity_flag::Verbosity;

use crate::commands::completions::CompletionShell;

use crate::config::ServerConfig;

/// CLI arguments for the MCP server.
#[derive(Parser)]
#[command(
    name = "prowlarr-mcp",
    about = "MCP server exposing the Prowlarr API",
    version
)]
pub(crate) struct Args {
    /// Optional subcommand. When omitted, the MCP server runs.
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Path to config.toml.
    #[arg(long, value_name = "PATH")]
    pub config: Option<std::path::PathBuf>,

    /// Logging verbosity: `-v` warn, `-vv` info, `-vvv` debug, `-vvvv` trace;
    /// `-q` silences output. When passed, overrides `[log] level` and
    /// `PROWLARR_LOG_LEVEL`; with neither set, the default is info. `RUST_LOG`
    /// overrides everything; setting it to `debug` or `trace` for `rmcp` prints
    /// whole MCP messages, secrets included.
    #[command(flatten)]
    pub verbosity: Verbosity,

    /// Expose and execute only tools explicitly annotated as read-only.
    #[arg(long)]
    pub read_only: bool,

    /// Override the upstream base URL.
    #[arg(long)]
    pub base_url: Option<String>,

    /// Override the API key.
    #[arg(long)]
    pub api_key: Option<String>,
}

/// Subcommands for the MCP server binary.
#[derive(Subcommand)]
pub(crate) enum Command {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: CompletionShell,
    },
    /// Generate man pages for the server and all subcommands into `<OUT_DIR>`.
    Man {
        /// Directory to write the generated man pages into (created if missing).
        out_dir: std::path::PathBuf,
    },
}

impl Args {
    /// Returns the `--base-url` and `--api-key` values as the loader's
    /// highest-precedence layer.
    #[must_use]
    pub(crate) fn config_overrides(&self) -> prowlarr_core::ConfigOverrides {
        prowlarr_core::ConfigOverrides {
            base_url: self.base_url.clone(),
            api_key: self
                .api_key
                .as_deref()
                .map(prowlarr_core::SecretString::from),
        }
    }
}

/// Applies the `--read-only` flag onto a loaded [`ServerConfig`].
pub(crate) fn apply_cli_overrides(config: &mut ServerConfig, args: &Args) {
    if args.read_only {
        config.mcp.read_only = true;
    }
}

/// Builds an authenticated [`ProwlarrClient`](prowlarr_core::ProwlarrClient)
/// from config (eager; no login flow).
///
/// # Errors
///
/// Returns the [`prowlarr_core::Error`] of
/// [`ProwlarrClient::from_config`](prowlarr_core::ProwlarrClient::from_config): a missing or
/// blank API key is a configuration failure, reported before serving starts.
pub(crate) fn create_api_client(
    config: &ServerConfig,
) -> prowlarr_core::Result<prowlarr_core::ProwlarrClient> {
    prowlarr_core::ProwlarrClient::from_config(&config.core)
}
