//! The CLI's input stream.

use std::io::BufRead;

/// Standard input as the CLI reads it: JSON bodies given as `-`, and the
/// answer to a destructive command's confirmation prompt.
pub struct Input<'a> {
    /// The stream itself.
    pub reader: &'a mut dyn BufRead,
    /// Whether a person can answer a prompt on it; without one, destructive
    /// commands refuse to run unless `--yes` is given.
    pub is_terminal: bool,
}
