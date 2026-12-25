//! `prowlarr-mcp completions`: generate a static shell completion script.

use std::io::{self, Write as _};

use anyhow::Context as _;
use clap::{Command, ValueEnum};
use clap_complete::{Shell, generate};
use clap_complete_nushell::Nushell;

/// Shells a static completion script can be generated for.
///
/// Extends `clap_complete`'s built-in [`Shell`] set with Nushell (via
/// `clap_complete_nushell`), which `clap_complete` does not ship.
#[derive(Clone, Copy, Debug, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    Nushell,
    #[value(name = "powershell")]
    PowerShell,
    Zsh,
}

/// Writes a static shell completion script for `cmd` to stdout.
///
/// Static completion scripts need no config, so this can run before the server
/// loads any configuration.
///
/// # Errors
///
/// Returns an error when stdout refuses the script. A reader that closed the
/// pipe early, such as `head`, is not an error.
pub(crate) fn run(shell: CompletionShell, mut cmd: Command) -> anyhow::Result<()> {
    let name = cmd.get_name().to_string();
    // `generate` panics on a write error, so it writes to memory.
    let mut out = Vec::new();
    match shell {
        CompletionShell::Bash => generate(Shell::Bash, &mut cmd, name, &mut out),
        CompletionShell::Elvish => generate(Shell::Elvish, &mut cmd, name, &mut out),
        CompletionShell::Fish => generate(Shell::Fish, &mut cmd, name, &mut out),
        CompletionShell::PowerShell => generate(Shell::PowerShell, &mut cmd, name, &mut out),
        CompletionShell::Zsh => generate(Shell::Zsh, &mut cmd, name, &mut out),
        CompletionShell::Nushell => generate(Nushell, &mut cmd, name, &mut out),
    }
    let mut stdout = io::stdout();
    match stdout.write_all(&out).and_then(|()| stdout.flush()) {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => {
            Err(error).context("writing the completion script")
        }
        Ok(()) | Err(_) => Ok(()),
    }
}
