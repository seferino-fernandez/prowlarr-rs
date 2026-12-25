//! `prowlarr man`: generate man pages for the CLI and all subcommands.

use std::fs;
use std::path::Path;

use crate::error::CliError;
use clap::Command;

/// Generates man pages for `cmd` and all subcommands into `out_dir`, creating
/// the directory if it does not exist.
///
/// Needs no config or API client, so this can run before any client is built.
pub(crate) fn run(cmd: Command, out_dir: &Path) -> Result<(), CliError> {
    fs::create_dir_all(out_dir)
        .and_then(|()| clap_mangen::generate_to(cmd, out_dir))
        .map_err(|error| {
            CliError::Runtime(format!(
                "writing man pages to '{}': {error}",
                out_dir.display()
            ))
        })
}
