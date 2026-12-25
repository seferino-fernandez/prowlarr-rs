//! Output streams and the terminal facts that decide table width and colour.

use std::io::{self, IsTerminal, Write};

use anstream::ColorChoice;
use prowlarr_core::env::Env;

/// A stream the CLI writes to, and whether it is a terminal.
///
/// A terminal stream gets tables sized to its width and, unless `NO_COLOR`
/// is set, colour. Any other stream gets full-width tables and colour only
/// with `CLICOLOR_FORCE`.
pub trait Stream: Write + 'static {
    /// Whether the stream is an interactive terminal.
    fn is_terminal(&self) -> bool {
        false
    }
}

impl Stream for Vec<u8> {}
impl Stream for io::Sink {}

impl Stream for io::Stdout {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl Stream for io::StdoutLock<'static> {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl Stream for io::Stderr {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

impl Stream for io::StderrLock<'static> {
    fn is_terminal(&self) -> bool {
        IsTerminal::is_terminal(self)
    }
}

/// Decides colour from `env` rather than the process environment, so a
/// caller's environment applies to the streams it passes in.
///
/// `NO_COLOR` wins, then `CLICOLOR_FORCE`, then `CLICOLOR=0`; otherwise a
/// terminal with a capable `TERM` gets colour.
pub(crate) fn color_choice(env: &impl Env, is_terminal: bool) -> ColorChoice {
    // A value that is not text is set, and is none of the words below.
    let value = |key: &str| {
        env.get(key)
            .unwrap_or_else(|_unreadable| Some("?".to_owned()))
    };
    let set = |key: &str| value(key).is_some_and(|value| !value.is_empty());
    if set("NO_COLOR") {
        ColorChoice::Never
    } else if set("CLICOLOR_FORCE") && value("CLICOLOR_FORCE").as_deref() != Some("0") {
        ColorChoice::Always
    } else if value("CLICOLOR").as_deref() == Some("0") {
        ColorChoice::Never
    } else if is_terminal && value("TERM").is_some_and(|term| term != "dumb") {
        ColorChoice::Always
    } else {
        ColorChoice::Never
    }
}

#[cfg(test)]
mod tests {
    use anstream::ColorChoice;
    use prowlarr_core::env::MapEnv;

    use super::color_choice;

    #[test]
    fn colour_follows_no_color_then_clicolor_force_then_the_terminal() {
        let term = MapEnv::new().with("TERM", "xterm-256color");
        let cases = [
            (MapEnv::new(), false, ColorChoice::Never),
            (term.clone(), false, ColorChoice::Never),
            (term.clone(), true, ColorChoice::Always),
            (MapEnv::new().with("TERM", "dumb"), true, ColorChoice::Never),
            (term.clone().with("NO_COLOR", "1"), true, ColorChoice::Never),
            (term.clone().with("NO_COLOR", ""), true, ColorChoice::Always),
            (term.with("CLICOLOR", "0"), true, ColorChoice::Never),
            (
                MapEnv::new().with("CLICOLOR_FORCE", "1"),
                false,
                ColorChoice::Always,
            ),
            (
                MapEnv::new().with("CLICOLOR_FORCE", "0"),
                false,
                ColorChoice::Never,
            ),
            (
                MapEnv::new()
                    .with("CLICOLOR_FORCE", "1")
                    .with("NO_COLOR", "1"),
                true,
                ColorChoice::Never,
            ),
        ];
        for (env, is_terminal, expected) in cases {
            assert_eq!(
                color_choice(&env, is_terminal),
                expected,
                "{env:?} {is_terminal}"
            );
        }
    }
}
