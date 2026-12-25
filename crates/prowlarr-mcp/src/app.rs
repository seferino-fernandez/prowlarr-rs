//! Runs the MCP server binary: operational commands, configuration, logging, then stdio.

use std::io::{IsTerminal as _, stderr};
use std::process::ExitCode;

use clap::{CommandFactory, Parser};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

use crate::commands::{completions, man};
use crate::config::ServerConfig;
use crate::shared::{self, Args, Command};
use crate::stdio;

/// Log level when neither `-v`/`-q`, `PROWLARR_LOG_LEVEL` nor `[log] level` sets one.
const DEFAULT_LOG_LEVEL: LevelFilter = LevelFilter::INFO;

/// Parses the command line and runs the requested command or the server.
pub(crate) async fn run() -> anyhow::Result<ExitCode> {
    let args = Args::parse();

    // Static completion scripts need no config, so emit and return early.
    if let Some(Command::Completions { shell }) = &args.command {
        completions::run(*shell, Args::command())?;
        return Ok(ExitCode::SUCCESS);
    }

    // Man pages need no config, so emit and return early.
    if let Some(Command::Man { out_dir }) = &args.command {
        man::run(Args::command(), out_dir)?;
        return Ok(ExitCode::SUCCESS);
    }

    let mut config = match ServerConfig::load(args.config.as_deref(), &args.config_overrides()) {
        Ok(config) => config,
        Err(error) => return Ok(config_failure(&error)),
    };

    // Level precedence: `RUST_LOG` > `-v`/`-q` > `[log] level` or
    // `PROWLARR_LOG_LEVEL` > info.
    let env_filter = EnvFilter::try_from_default_env().ok();
    let level = if env_filter.is_some() {
        None
    } else if args.verbosity.is_present() {
        Some(Ok(args.verbosity.tracing_level_filter()))
    } else {
        Some(configured_level(config.core.log.level.as_deref()))
    };
    let level_filter = match level {
        Some(Ok(level) | Err(level)) => level,
        None => DEFAULT_LOG_LEVEL,
    };
    install_subscriber(env_filter.unwrap_or_else(|| {
        // Below info, rmcp prints whole messages: every request and result at
        // trace, and those it cannot parse at debug. They hold passwords and
        // API keys, so only `RUST_LOG` can turn that on.
        let rmcp_filter = level_filter.min(LevelFilter::INFO);
        EnvFilter::new(format!(
            "prowlarr_core={level_filter},prowlarr_mcp={level_filter},rmcp={rmcp_filter}"
        ))
    }))?;
    if let Some(Err(_)) = level {
        // The value is not echoed: a mistyped secret could land in this setting.
        tracing::warn!(
            "the configured log level (PROWLARR_LOG_LEVEL or [log] level) is not a valid level; \
             using {DEFAULT_LOG_LEVEL}"
        );
    }

    shared::apply_cli_overrides(&mut config, &args);

    // A missing or blank API key is a configuration error: report it like
    // the CLI does, before announcing the server or touching the transport.
    let api_client = match shared::create_api_client(&config) {
        Ok(client) => client,
        Err(error) => return Ok(config_failure(&error)),
    };

    tracing::info!(read_only = config.mcp.read_only, "prowlarr-mcp starting");

    stdio::serve(&config, api_client).await?;
    Ok(ExitCode::SUCCESS)
}

/// Installs the process-wide subscriber on stderr, in colour only on a
/// terminal and without `NO_COLOR`.
///
/// # Errors
///
/// Returns an error when a global `tracing` subscriber is already installed.
fn install_subscriber(filter: EnvFilter) -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_writer(stderr)
        // An explicit `with_ansi` replaces the subscriber's own `NO_COLOR` check.
        .with_ansi(
            stderr().is_terminal()
                && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
        )
        .with_env_filter(filter)
        .try_init()
        .map_err(|error| anyhow::anyhow!("cannot install the log subscriber: {error}"))
}

/// Reports a configuration failure the way the `prowlarr` CLI does: one
/// `<binary>: <public message>` line on stderr, then exit status 1.
#[expect(
    clippy::print_stderr,
    reason = "a configuration failure is reported before logging is set up, so stderr is the only channel"
)]
fn config_failure(error: &prowlarr_core::Error) -> ExitCode {
    eprintln!("prowlarr-mcp: {}", error.public_message());
    ExitCode::FAILURE
}

/// The configured level, [`DEFAULT_LOG_LEVEL`] when none is set, or
/// `Err(DEFAULT_LOG_LEVEL)` when the configured one is not a level.
fn configured_level(configured: Option<&str>) -> Result<LevelFilter, LevelFilter> {
    configured.map_or(Ok(DEFAULT_LOG_LEVEL), |level| {
        level.trim().parse().map_err(|_error| DEFAULT_LOG_LEVEL)
    })
}

#[cfg(test)]
mod tests {
    use super::{EnvFilter, install_subscriber};

    #[test]
    fn a_second_subscriber_is_an_error() {
        // The first call may itself find a subscriber when tests share a process.
        drop(install_subscriber(EnvFilter::new("off")));
        assert!(
            install_subscriber(EnvFilter::new("off"))
                .is_err_and(|error| error.to_string().contains("log subscriber"))
        );
    }
}
