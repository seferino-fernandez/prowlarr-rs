//! The `prowlarr` binary: a thin shell over [`prowlarr_cli::run`].

use std::io::{IsTerminal, stderr, stdin, stdout};
use std::process::ExitCode;

use clap_complete::CompleteEnv;
use prowlarr_cli::Input;

fn main() -> ExitCode {
    // Dynamic completion exits before any output is written.
    CompleteEnv::with_factory(prowlarr_cli::command).complete();
    let input = Input {
        is_terminal: stdin().is_terminal(),
        reader: &mut stdin().lock(),
    };
    let (out, err) = (&mut stdout().lock(), &mut stderr().lock());
    prowlarr_cli::run(std::env::args_os(), out, err, input)
}
