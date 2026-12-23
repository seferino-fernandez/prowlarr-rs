//! The command line: global options, catalogue commands and operational commands.

use std::path::PathBuf;

use clap::{ArgMatches, FromArgMatches, Parser, Subcommand};
use clap_verbosity_flag::Verbosity;

use crate::catalogue::Invocation;
use crate::commands::completions;
use crate::output::OutputFormat;

/// Help heading of the options every command accepts.
const GLOBAL: &str = "Global options";

#[derive(Parser)]
#[command(name = "prowlarr", about = "Prowlarr from the terminal", version)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,

    /// Output format; piping does not change it.
    #[arg(short, long, global = true, default_value = "table", help_heading = GLOBAL)]
    pub(crate) output: OutputFormat,

    // The core loader reads the configuration variables and owns their
    // precedence, so the help names them in text: clap's `env` would read them
    // a second time, from the process instead of the injected environment,
    // and the help could never show a value.
    #[arg(
        long,
        global = true,
        help_heading = GLOBAL,
        help = "Path to config.toml [env: PROWLARR_CONFIG]"
    )]
    pub(crate) config: Option<PathBuf>,

    #[arg(
        long,
        global = true,
        help_heading = GLOBAL,
        help = "Override the upstream base URL [env: PROWLARR_BASE_URL]"
    )]
    pub(crate) base_url: Option<String>,

    #[arg(
        long,
        global = true,
        help_heading = GLOBAL,
        help = "Override the API key [env: PROWLARR_API_KEY]",
        long_help = "Override the API key [env: PROWLARR_API_KEY]\n\nPrefer PROWLARR_API_KEY or config to avoid exposing the key in process listings (e.g. ps)."
    )]
    pub(crate) api_key: Option<String>,

    /// Run destructive commands without asking.
    ///
    /// Without it, a destructive command asks `[y/N]` on stderr when stdin is
    /// a terminal, and refuses to run when it is not.
    #[arg(short, long, global = true, help_heading = GLOBAL)]
    pub(crate) yes: bool,

    /// Logging verbosity. `-v` warn, `-vv` info, `-vvv` debug, `-vvvv` trace;
    /// `-q` silences output. Place before the subcommand: `prowlarr -v status`.
    /// Without these flags, `PROWLARR_LOG_LEVEL` or `[log] level` applies;
    /// with none of them set, only errors are reported. `RUST_LOG` overrides
    /// all of them.
    #[command(flatten, next_help_heading = GLOBAL)]
    pub(crate) verbosity: Verbosity,
}

/// Every top-level command: the curated catalogue commands, then the
/// operational ones.
pub(crate) enum Command {
    /// A curated command from the operation catalogue.
    Operation(Box<dyn Invocation>),
    /// A command that needs no server.
    Operational(Operational),
}

#[derive(Subcommand)]
pub(crate) enum Operational {
    /// Generate a shell completion script (bash, elvish, fish, nushell,
    /// powershell, zsh).
    Completions {
        /// Shell to generate the completion script for.
        shell: completions::CompletionShell,
    },
    /// Generate man pages for the CLI and all subcommands into `<OUT_DIR>`.
    Man {
        /// Directory to write the generated man pages into (created if missing).
        out_dir: PathBuf,
    },
}

impl FromArgMatches for Command {
    fn from_arg_matches(matches: &ArgMatches) -> Result<Self, clap::Error> {
        match matches.subcommand_name() {
            Some(name) if Operational::has_subcommand(name) => {
                Ok(Self::Operational(Operational::from_arg_matches(matches)?))
            }
            _ => Ok(Self::Operation(crate::catalogue::invocation(matches)?)),
        }
    }

    fn update_from_arg_matches(&mut self, matches: &ArgMatches) -> Result<(), clap::Error> {
        *self = Self::from_arg_matches(matches)?;
        Ok(())
    }
}

impl Subcommand for Command {
    fn augment_subcommands(command: clap::Command) -> clap::Command {
        Operational::augment_subcommands(crate::catalogue::augment(command))
    }

    fn augment_subcommands_for_update(command: clap::Command) -> clap::Command {
        Self::augment_subcommands(command)
    }

    fn has_subcommand(name: &str) -> bool {
        crate::catalogue::has_command(name) || Operational::has_subcommand(name)
    }
}
