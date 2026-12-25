//! Runs one command line: parse, decode input, resolve configuration, call
//! Prowlarr, emit.

use std::ffi::OsString;
use std::io::{BufWriter, IsTerminal, Write};
use std::process::ExitCode;
use std::str::FromStr;

use anstream::{AutoStream, ColorChoice};
use clap::{CommandFactory, Parser};
use clap_verbosity_flag::Verbosity;
use prowlarr_core::env::{Env, MapEnv, SystemEnv};
use prowlarr_core::{Config, ConfigOverrides, ProwlarrClient, SecretString};
use tracing_subscriber::filter::LevelFilter;

use crate::args::{Cli, Command, Operational};
use crate::commands::{completions, man};
use crate::confirm::confirm;
use crate::error::CliError;
use crate::input::Input;
use crate::output::{Outcome, OutputFormat, TableStyle, TableWidth, emit, printable};
use crate::stream::{Stream, color_choice};

/// Returns the command tree, for shell completion and documentation tools.
///
/// # Examples
///
/// ```
/// let cmd = prowlarr_cli::command();
/// assert_eq!(cmd.get_name(), "prowlarr");
/// ```
pub fn command() -> clap::Command {
    Cli::command()
}

/// Runs the CLI with `argv` (program name first) and the given streams,
/// returning the process exit code.
///
/// Command data goes to `out`; usage errors, failures and outcome notes go to
/// `err` after `out` is flushed. A destructive command asks on `err` and reads
/// the answer from `stdin` when it is a terminal. A broken pipe on `out` is a silent success.
/// Tables fit `out`'s width when it is a terminal and are never truncated
/// otherwise; colour follows `NO_COLOR` and `CLICOLOR_FORCE`.
/// Tracing is the one exception to the injected streams: its global
/// subscriber writes to the process stderr, because it must be `'static`.
///
/// # Panics
///
/// Panics when a command that calls the API is run from inside a Tokio
/// runtime, because the call builds and blocks on its own.
pub fn run<I, T>(argv: I, out: &mut dyn Stream, err: &mut dyn Stream, stdin: Input<'_>) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_with_env(argv, &SystemEnv, out, err, stdin)
}

/// Runs the CLI like [`run`], reading configuration and colour variables from
/// `env`.
///
/// `RUST_LOG`, the log output's `NO_COLOR` and the proxy variables are still
/// read from the process.
///
/// # Examples
///
/// ```
/// use std::io::Cursor;
/// use std::process::ExitCode;
///
/// use prowlarr_cli::{Input, run_with_env};
/// use prowlarr_core::env::MapEnv;
///
/// let mut out = Vec::new();
/// let mut err = Vec::new();
/// let mut stdin = Cursor::new(Vec::new());
/// let code = run_with_env(
///     ["prowlarr", "completions", "bash"],
///     &MapEnv::new(),
///     &mut out,
///     &mut err,
///     Input {
///         reader: &mut stdin,
///         is_terminal: false,
///     },
/// );
/// assert_eq!(code, ExitCode::SUCCESS);
/// assert!(!out.is_empty());
/// assert!(err.is_empty());
/// ```
///
/// # Panics
///
/// Panics when a command that calls the API is run from inside a Tokio
/// runtime, because the call builds and blocks on its own.
pub fn run_with_env<I, T>(
    argv: I,
    env: &impl Env,
    out: &mut dyn Stream,
    err: &mut dyn Stream,
    stdin: Input<'_>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_from(argv, Source::Config(env), out, err, stdin)
}

/// Runs the CLI like [`run`] against a caller-supplied `client`.
///
/// Nothing is read from the environment: no configuration is loaded, so
/// `--config`, `--base-url` and `--api-key` are ignored, only `-v`/`-q` set
/// the log level, and output is never coloured. `RUST_LOG` still applies to
/// the log output.
///
/// # Panics
///
/// Panics when a command that calls the API is run from inside a Tokio
/// runtime, because the call builds and blocks on its own.
pub fn run_with_client<I, T>(
    argv: I,
    client: ProwlarrClient,
    out: &mut dyn Stream,
    err: &mut dyn Stream,
    stdin: Input<'_>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    run_from(argv, Source::<MapEnv>::Client(client), out, err, stdin)
}

/// Where a run gets its client: configuration read from an environment, or
/// a client the caller built.
enum Source<'env, E> {
    Config(&'env E),
    Client(ProwlarrClient),
}

impl<E: Env> Source<'_, E> {
    fn color(&self, is_terminal: bool) -> ColorChoice {
        match self {
            Self::Config(env) => color_choice(*env, is_terminal),
            Self::Client(_) => color_choice(&MapEnv::new(), is_terminal),
        }
    }
}

fn run_from<I, T, E: Env>(
    argv: I,
    source: Source<'_, E>,
    out: &mut dyn Stream,
    err: &mut dyn Stream,
    stdin: Input<'_>,
) -> ExitCode
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let out_color = source.color(out.is_terminal());
    let style = TableStyle {
        width: TableWidth::detect(out.is_terminal()),
        color: out_color != ColorChoice::Never,
    };
    // Without colour nothing below writes colour codes, so the data passes
    // through as it is instead of being scanned for codes to strip.
    let out_color = match out_color {
        ColorChoice::Never => ColorChoice::AlwaysAnsi,
        color @ (ColorChoice::Auto | ColorChoice::AlwaysAnsi | ColorChoice::Always) => color,
    };
    let err_color = source.color(err.is_terminal());
    let err: &mut (dyn Write + 'static) = err;
    let mut err = AutoStream::new(err, err_color);
    let err: &mut dyn Write = &mut err;
    let out: &mut (dyn Write + 'static) = out;
    let mut data = Data {
        stream: BufWriter::with_capacity(OUTPUT_BUFFER_BYTES, AutoStream::new(out, out_color)),
        style,
    };
    let result = try_run(argv, source, &mut data, err, stdin).and_then(|outcome| {
        data.flush()?;
        Ok(outcome)
    });
    // Do not retry buffered bytes on drop after a failed write or flush.
    let (_out, _buffer) = data.stream.into_parts();
    match result {
        Ok(outcome) => report_outcome(err, outcome),
        Err(error) => report_error(err, error),
    }
}

/// Size of the output buffer. The JSON writer writes a few bytes at a time and
/// a long list runs to megabytes, so the default 8 KiB would mean thousands
/// of small writes.
const OUTPUT_BUFFER_BYTES: usize = 64 * 1024;

/// The stream command data goes to, and the table style that suits it.
struct Data<W> {
    stream: W,
    style: TableStyle,
}

impl<W: Write> Write for Data<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.stream.write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

fn try_run<I, T, W: Write, E: Env>(
    argv: I,
    source: Source<'_, E>,
    out: &mut Data<W>,
    err: &mut dyn Write,
    mut stdin: Input<'_>,
) -> Result<Outcome, CliError>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let Cli {
        command,
        output,
        config,
        base_url,
        api_key,
        yes,
        verbosity,
    } = match Cli::try_parse_from(argv) {
        Ok(cli) => cli,
        Err(error) if !error.use_stderr() => {
            write!(out, "{}", error.render())?;
            return Ok(Outcome::Success);
        }
        Err(error) => return Err(error.into()),
    };
    let invocation = match command {
        Command::Operational(operational) => {
            operational_command(operational, out)?;
            return Ok(Outcome::Success);
        }
        Command::Operation(invocation) => invocation,
    };

    // Flag combinations clap cannot express fail before config or network I/O.
    if let Err(message) = invocation.check() {
        return Err(argument_conflict(invocation.path(), message).into());
    }
    if !output.supports(&invocation.view()) {
        return Err(unsupported_output(invocation.path(), output).into());
    }
    let prepared = invocation.prepare(&mut *stdin.reader)?;

    let client = match source {
        Source::Client(client) => {
            init_logging(err, verbosity, None);
            client
        }
        Source::Config(env) => {
            let overrides = ConfigOverrides {
                base_url,
                api_key: api_key.map(SecretString::from),
            };
            let config = Config::load_with_env(config.as_deref(), &overrides, env)?;
            init_logging(err, verbosity, config.log.level.as_deref());
            ProwlarrClient::from_config(&config)?
        }
    };
    if let Some(confirmation) = prepared.confirmation() {
        confirm(&confirmation, yes, &mut stdin, err)?;
    }

    let result = block_on(prepared.run(&client))??;
    let style = out.style;
    emit(out, output, style, &result)?;
    Ok(result.outcome)
}

/// Runs `future` to its end on a runtime of its own.
///
/// Work left on the runtime's blocking threads is not waited for. A DNS lookup
/// is such work: it cannot be interrupted, so after a connect timeout it would
/// hold the process for as long as the system resolver keeps trying.
fn block_on<F: Future>(future: F) -> Result<F::Output, CliError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Runtime(format!("starting the async runtime: {error}")))?;
    let output = runtime.block_on(future);
    runtime.shutdown_background();
    Ok(output)
}

fn operational_command(command: Operational, out: &mut impl Write) -> Result<(), CliError> {
    match command {
        Operational::Completions { shell } => {
            out.write_all(&completions::run(shell, Cli::command()))?;
        }
        Operational::Man { out_dir } => man::run(Cli::command(), &out_dir)?,
    }
    Ok(())
}

/// Formats `message` as an argument conflict with the usage of the command at
/// `path`.
fn argument_conflict((group, leaf): (&str, &str), message: String) -> clap::Error {
    let mut cli = Cli::command();
    cli.build();
    let command = cli
        .find_subcommand_mut(group)
        .and_then(|group| group.find_subcommand_mut(leaf));
    match command {
        Some(command) => command.error(clap::error::ErrorKind::ArgumentConflict, message),
        None => cli.error(clap::error::ErrorKind::ArgumentConflict, message),
    }
}

/// Rejects an `--output` format the command's view cannot write.
fn unsupported_output(path: (&str, &str), output: OutputFormat) -> clap::Error {
    let (group, leaf) = path;
    let message = format!(
        "--output {} is not supported by {group} {leaf}",
        output.name()
    );
    argument_conflict(path, message)
}

fn report_outcome(err: &mut dyn Write, outcome: Outcome) -> ExitCode {
    match outcome {
        Outcome::Success => ExitCode::SUCCESS,
        Outcome::Failed(message) => {
            report(err, &message);
            ExitCode::from(3)
        }
        Outcome::Pending(message) => {
            report(err, &message);
            ExitCode::from(4)
        }
    }
}

fn report_error(err: &mut dyn Write, error: CliError) -> ExitCode {
    let code = error.exit_code();
    match error {
        CliError::Usage(error) => {
            if let Err(error) = write!(err, "{}", error.render()) {
                report(err, &format_args!("printing usage: {error}"));
            }
        }
        CliError::Output(error) if error.kind() == std::io::ErrorKind::BrokenPipe => {}
        error @ (CliError::Runtime(_)
        | CliError::Output(_)
        | CliError::NonInteractive(_)
        | CliError::Pending(_)) => {
            report(err, &error);
        }
    }
    code
}

/// Writes the one `prowlarr: <message>` line that explains a non-zero exit.
///
/// The message can quote Prowlarr, so it is made safe for a terminal.
fn report(err: &mut dyn Write, message: &dyn std::fmt::Display) {
    let style = anstyle::Style::new()
        .bold()
        .fg_color(Some(anstyle::AnsiColor::Red.into()));
    // Nowhere is left to report a failure to write the report itself.
    let message = printable(&message.to_string());
    let _ignored = writeln!(err, "{style}prowlarr:{style:#} {message}");
}

/// Log level when neither `-v`/`-q`, `PROWLARR_LOG_LEVEL` nor `[log] level` sets one.
const DEFAULT_LOG_LEVEL: LevelFilter = LevelFilter::ERROR;

/// Installs the process-wide subscriber on stderr, warning on `err` when the
/// configured level is invalid.
fn init_logging(err: &mut dyn Write, verbosity: Verbosity, configured: Option<&str>) {
    let level = log_level(verbosity, configured).unwrap_or_else(|| {
        report(
            err,
            &format_args!(
                "warning: invalid log level in PROWLARR_LOG_LEVEL or [log] level; using {DEFAULT_LOG_LEVEL}"
            ),
        );
        DEFAULT_LOG_LEVEL
    });
    // `RUST_LOG` (via `try_from_default_env`) overrides the resolved level.
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        tracing_subscriber::EnvFilter::new(format!("prowlarr_core={level},prowlarr_cli={level}"))
    });
    // A second run in the same process keeps the subscriber already installed.
    let _already_installed = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        // An explicit `with_ansi` replaces the subscriber's own `NO_COLOR` check.
        .with_ansi(
            IsTerminal::is_terminal(&std::io::stderr())
                && std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty()),
        )
        .try_init();
}

/// Resolves the log level: an explicit `-v`/`-q` wins, then the configured
/// `log.level`, then [`DEFAULT_LOG_LEVEL`]. `None` when the configured level
/// decides and is invalid.
fn log_level(verbosity: Verbosity, configured: Option<&str>) -> Option<LevelFilter> {
    if verbosity.is_present() {
        Some(verbosity.tracing_level_filter())
    } else {
        configured.map_or(Some(DEFAULT_LOG_LEVEL), |level| {
            LevelFilter::from_str(level).ok()
        })
    }
}

#[cfg(test)]
mod outcome_tests {
    use super::{ExitCode, Outcome, report_outcome};

    fn report(outcome: Outcome) -> (ExitCode, String) {
        let mut err = Vec::new();
        let code = report_outcome(&mut anstream::AutoStream::never(&mut err), outcome);
        (code, String::from_utf8(err).unwrap_or_default())
    }

    #[test]
    fn outcome_exit_codes_and_notes() {
        assert_eq!(report(Outcome::Success), (ExitCode::SUCCESS, String::new()));
        assert_eq!(
            report(Outcome::Failed("invalid".into())),
            (ExitCode::from(3), "prowlarr: invalid\n".to_owned())
        );
        assert_eq!(
            report(Outcome::Pending("running".into())),
            (ExitCode::from(4), "prowlarr: running\n".to_owned())
        );
    }
}

#[cfg(test)]
mod block_on_tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::block_on;

    #[test]
    fn a_stuck_blocking_thread_does_not_hold_the_result() {
        const STUCK: Duration = Duration::from_secs(10);
        let begun = Instant::now();
        let output = block_on(async {
            let (started, running) = mpsc::channel();
            let _stuck = tokio::task::spawn_blocking(move || {
                started.send(()).expect("the test waits for the thread");
                std::thread::sleep(STUCK);
            });
            running.recv().expect("the thread starts");
            "done"
        });

        assert_eq!(output.expect("the runtime starts"), "done");
        assert!(begun.elapsed() < STUCK, "waited for the stuck thread");
    }
}

#[cfg(test)]
mod log_level_tests {
    use super::{Cli, log_level};
    use clap::Parser;

    fn resolve(args: &[&str], configured: Option<&str>) -> Option<String> {
        let cli = Cli::try_parse_from(args).ok()?;
        log_level(cli.verbosity, configured).map(|level| level.to_string())
    }

    #[test]
    fn no_flag_or_configured_level_reports_only_errors() {
        assert_eq!(
            resolve(&["prowlarr", "status"], None).as_deref(),
            Some("error")
        );
    }

    #[test]
    fn configured_level_applies_without_a_flag() {
        assert_eq!(
            resolve(&["prowlarr", "status"], Some("debug")).as_deref(),
            Some("debug")
        );
    }

    #[test]
    fn an_invalid_configured_level_is_rejected() {
        assert_eq!(resolve(&["prowlarr", "status"], Some("loud")), None);
    }

    #[test]
    fn explicit_flag_overrides_configured_level() {
        assert_eq!(
            resolve(&["prowlarr", "-v", "status"], Some("loud")).as_deref(),
            Some("warn")
        );
        assert_eq!(
            resolve(&["prowlarr", "-q", "status"], Some("debug")).as_deref(),
            Some("off")
        );
    }
}
