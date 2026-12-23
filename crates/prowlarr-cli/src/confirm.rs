//! The gate a destructive command passes before it sends anything.
//!
//! The catalogue policy decides which commands are destructive. `--yes` skips
//! the gate. Otherwise a terminal on stdin is asked `Proceed? [y/N]` on
//! stderr, and without one the command refuses, so a script never destroys
//! anything it did not opt into.

use std::io::{BufRead, Write};

use crate::error::CliError;
use crate::input::Input;

/// What a destructive command is about to do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Confirmation {
    /// The command path, such as `indexers delete`.
    pub(crate) command: String,
    /// The action in a sentence, such as `delete Prowlarr indexer 7`.
    pub(crate) action: String,
}

impl Confirmation {
    /// Describes running the operation titled `title` on `target` through
    /// `group leaf`.
    pub(crate) fn new((group, leaf): (&str, &str), title: &str, target: Option<String>) -> Self {
        let mut chars = title.chars();
        let mut action: String = chars
            .next()
            .map_or_default(|first| first.to_lowercase().chain(chars).collect());
        if let Some(target) = target {
            action.push(' ');
            action.push_str(&target);
        }
        Self {
            command: format!("{group} {leaf}"),
            action,
        }
    }
}

/// Lets the command run when `yes` is set or the person at the terminal
/// answers `y` or `yes`.
///
/// # Errors
///
/// Returns [`CliError::NonInteractive`] (exit 2) when there is no terminal to
/// ask and `yes` is false, or [`CliError::Runtime`] (exit 1) when the
/// interactive prompt is declined or cannot be written or read.
pub(crate) fn confirm(
    confirmation: &Confirmation,
    yes: bool,
    input: &mut Input<'_>,
    prompt: &mut dyn Write,
) -> Result<(), CliError> {
    if yes {
        return Ok(());
    }
    if !input.is_terminal {
        return Err(CliError::NonInteractive(format!(
            "{} is destructive; pass --yes to run it non-interactively",
            confirmation.command
        )));
    }
    write!(
        prompt,
        "prowlarr: about to {}. Proceed? [y/N] ",
        confirmation.action
    )
    .and_then(|()| prompt.flush())
    .map_err(|error| CliError::Runtime(format!("writing the confirmation prompt: {error}")))?;
    if accepted(input.reader)
        .map_err(|error| CliError::Runtime(format!("reading the confirmation answer: {error}")))?
    {
        Ok(())
    } else {
        Err(CliError::Runtime("aborted; nothing was sent".to_owned()))
    }
}

fn accepted(reader: &mut dyn BufRead) -> std::io::Result<bool> {
    let mut answer = String::new();
    reader.read_line(&mut answer)?;
    let answer = answer.trim();
    Ok(answer.eq_ignore_ascii_case("y") || answer.eq_ignore_ascii_case("yes"))
}
