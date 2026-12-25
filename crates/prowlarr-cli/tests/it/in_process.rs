//! The CLI run in-process with buffers for its streams.

#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use prowlarr_core::Method;
use prowlarr_core::env::MapEnv;

use crate::common::{Prowlarr, answer_one_request, unreachable_url};

/// What one in-process run returned and wrote.
struct Run {
    code: ExitCode,
    out: String,
    err: String,
}

fn run(argv: &[&str], env: &MapEnv, stdin: &str) -> Run {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = prowlarr_cli::run_with_env(
        std::iter::once("prowlarr").chain(argv.iter().copied()),
        env,
        &mut out,
        &mut err,
        prowlarr_cli::Input {
            reader: &mut stdin.as_bytes(),
            is_terminal: false,
        },
    );
    Run {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}

/// An environment whose `PROWLARR_CONFIG` names a file that does not exist,
/// so any run that loads configuration fails.
fn missing_config(dir: &tempfile::TempDir) -> MapEnv {
    let missing: PathBuf = dir.path().join("missing.toml");
    MapEnv::new().with("PROWLARR_CONFIG", missing.to_str().unwrap())
}

#[test]
fn malformed_stdin_body_fails_before_the_config_is_loaded() {
    let dir = tempfile::tempdir().unwrap();

    let run = run(
        &["indexers", "create", "-"],
        &missing_config(&dir),
        "{not json",
    );

    assert_eq!(run.code, ExitCode::FAILURE);
    assert_eq!(run.out, "");
    assert_eq!(
        run.err,
        "prowlarr: parsing JSON from stdin: key must be a string at line 1 column 2\n"
    );
}

#[test]
fn a_missing_config_file_fails_a_command_that_calls_the_api() {
    let dir = tempfile::tempdir().unwrap();

    let run = run(&["status"], &missing_config(&dir), "");

    assert_eq!(run.code, ExitCode::FAILURE);
    assert!(
        run.err.starts_with("prowlarr: ") && run.err.contains("missing.toml"),
        "{}",
        run.err
    );
}

#[test]
fn completions_are_written_to_out_without_config() {
    let dir = tempfile::tempdir().unwrap();

    let run = run(&["completions", "bash"], &missing_config(&dir), "");

    assert_eq!(run.code, ExitCode::SUCCESS);
    assert!(run.out.contains("_prowlarr()"), "{}", run.out);
    assert_eq!(run.err, "");
}

#[test]
fn man_pages_are_written_to_the_directory_without_config() {
    let dir = tempfile::tempdir().unwrap();
    let pages = dir.path().join("man");

    let run = run(&["man", pages.to_str().unwrap()], &missing_config(&dir), "");

    assert_eq!(run.code, ExitCode::SUCCESS);
    assert!(pages.join("prowlarr.1").is_file());
    assert!(pages.join("prowlarr-indexers-create.1").is_file());
    assert_eq!(run.err, "");
}

#[test]
fn a_man_page_directory_that_cannot_be_made_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("file");
    std::fs::write(&file, "").unwrap();
    let pages = file.join("man");

    let run = run(&["man", pages.to_str().unwrap()], &missing_config(&dir), "");

    assert_eq!(run.code, ExitCode::FAILURE);
    let expected = format!("prowlarr: writing man pages to '{}': ", pages.display());
    assert!(run.err.starts_with(&expected), "{}", run.err);
}

#[test]
fn help_exits_0_and_is_written_to_out() {
    let run = run(&["--help"], &MapEnv::new(), "");

    assert_eq!(run.code, ExitCode::SUCCESS);
    assert!(run.out.contains("Usage: prowlarr"), "{}", run.out);
    assert_eq!(run.err, "");
}

#[test]
fn the_short_output_flag_selects_json() {
    let server = Prowlarr::new();
    server.on(Method::GET, "/api/v1/system/status").json(
        200,
        &serde_json::json!({"appName": "Prowlarr", "version": "1.2.3"}),
    );

    let run = server
        .bare_command()
        .args(["-o", "json", "status"])
        .assert();

    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    let json: serde_json::Value = serde_json::from_str(&run.out).unwrap();
    assert_eq!(json["version"], "1.2.3");
}

#[test]
fn a_usage_error_exits_2_and_is_written_to_err() {
    let run = run(&["indexers", "nonsense"], &MapEnv::new(), "");

    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(run.out, "");
    assert!(run.err.starts_with("error: "), "{}", run.err);
}

/// A Prowlarr that lists one tag.
fn with_tags() -> Prowlarr {
    let server = Prowlarr::new();
    server
        .on(Method::GET, "/api/v1/tag")
        .json(200, &serde_json::json!([{"id": 1, "label": "movies"}]));
    server
}

/// An environment pointing the CLI at `url`.
fn env_at(url: String) -> MapEnv {
    MapEnv::new()
        .with("PROWLARR_BASE_URL", url)
        .with("PROWLARR_API_KEY", "test-key")
        .with(
            "PROWLARR_CONFIG",
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/empty-config.toml"
            ),
        )
}

/// An environment pointing the CLI at a port nothing listens on, so every
/// request fails to connect.
fn unreachable_env() -> MapEnv {
    env_at(unreachable_url())
}

/// An environment pointing the CLI at a Prowlarr that answers one request
/// with one tag.
fn tags_env() -> MapEnv {
    let (url, _request) = answer_one_request(&serde_json::json!([{"id": 1, "label": "movies"}]));
    env_at(url)
}

#[test]
fn an_unsupported_output_format_exits_2_before_any_request() {
    let server = Prowlarr::new();

    let run = server
        .bare_command()
        .args(["--output", "csv", "log-files", "get", "x.txt"])
        .assert();

    assert_eq!(run.code, ExitCode::from(2));
    assert_eq!(run.out, "");
    assert!(
        run.err
            .contains("--output csv is not supported by log-files get"),
        "{}",
        run.err
    );
    assert_eq!(server.sent(), []);
}

#[test]
fn a_table_from_an_injected_client_has_no_escape_codes() {
    let server = with_tags();

    let run = server.bare_command().args(["tags", "list"]).assert();

    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert!(run.out.contains("movies"), "{}", run.out);
    assert!(!run.out.contains("\x1b["), "{:?}", run.out);
}

#[test]
fn no_color_keeps_escape_codes_out_of_a_table() {
    let run = run(
        &["tags", "list"],
        &tags_env().with("NO_COLOR", "1").with("CLICOLOR_FORCE", "1"),
        "",
    );

    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert!(run.out.contains("movies"), "{}", run.out);
    assert!(!run.out.contains("\x1b["), "{:?}", run.out);
}

#[test]
fn clicolor_force_colours_a_table_header_on_a_buffer() {
    let run = run(
        &["tags", "list"],
        &tags_env().with("CLICOLOR_FORCE", "1"),
        "",
    );

    assert_eq!(run.code, ExitCode::SUCCESS, "{}", run.err);
    assert!(run.out.contains("movies"), "{}", run.out);
    assert!(run.out.contains("\x1b["), "{:?}", run.out);
}

#[test]
fn data_with_escape_codes_passes_through_unchanged() {
    const LABEL: &str = "\x1b[31mred\x1b[0m";
    for variable in [None, Some("NO_COLOR"), Some("CLICOLOR_FORCE")] {
        let (url, _request) = answer_one_request(&serde_json::json!([{"id": 1, "label": LABEL}]));
        let env = variable
            .into_iter()
            .fold(env_at(url), |env, name| env.with(name, "1"));

        let run = run(&["--output", "csv", "tags", "list"], &env, "");

        assert_eq!(run.code, ExitCode::SUCCESS, "{variable:?}: {}", run.err);
        assert_eq!(run.out, format!("id,label\n1,{LABEL}\n"), "{variable:?}");
    }
}

#[test]
fn no_color_keeps_escape_codes_out_of_the_failure_report() {
    let run = run(
        &["tags", "list"],
        &unreachable_env()
            .with("NO_COLOR", "1")
            .with("CLICOLOR_FORCE", "1"),
        "",
    );

    assert_eq!(run.code, ExitCode::FAILURE);
    assert!(run.err.starts_with("prowlarr: "), "{:?}", run.err);
    assert!(!run.err.contains("\x1b["), "{:?}", run.err);
}

#[test]
fn clicolor_force_colours_the_failure_report_on_a_buffer() {
    let run = run(
        &["tags", "list"],
        &unreachable_env().with("CLICOLOR_FORCE", "1"),
        "",
    );

    assert_eq!(run.code, ExitCode::FAILURE);
    assert!(run.err.starts_with("\x1b["), "{:?}", run.err);
}

/// Records the size of every write it receives.
#[derive(Default)]
struct WriteSizes(Vec<usize>);

impl Write for WriteSizes {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.push(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl prowlarr_cli::Stream for WriteSizes {}

#[test]
fn a_long_list_goes_out_in_large_writes() {
    let tags: Vec<_> = (1..=5000)
        .map(|id| serde_json::json!({"id": id, "label": format!("tag-{id}")}))
        .collect();
    let (url, _request) = answer_one_request(&serde_json::json!(tags));
    let mut out = WriteSizes::default();
    let mut err = Vec::new();

    let code = prowlarr_cli::run_with_env(
        ["prowlarr", "--output", "json", "tags", "list"],
        &env_at(url),
        &mut out,
        &mut err,
        prowlarr_cli::Input {
            reader: &mut io::empty(),
            is_terminal: false,
        },
    );

    assert_eq!(code, ExitCode::SUCCESS, "{}", String::from_utf8_lossy(&err));
    let (last, full) = out.0.split_last().unwrap();
    assert!(full.len() > 2, "{:?}", out.0);
    assert!(
        full.iter().all(|size| (60_000..=65_536).contains(size)),
        "{:?}",
        out.0
    );
    assert!(*last <= 65_536, "{:?}", out.0);
}

/// A reader that has gone away, as a closed pipe leaves stdout.
struct ClosedPipe;

impl Write for ClosedPipe {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(io::ErrorKind::BrokenPipe.into())
    }
}

impl prowlarr_cli::Stream for ClosedPipe {}

#[test]
fn a_broken_pipe_on_out_exits_0_and_reports_nothing() {
    let server = with_tags();
    let mut err = Vec::new();

    let code = prowlarr_cli::run_with_client(
        ["prowlarr", "tags", "list"],
        server.client(),
        &mut ClosedPipe,
        &mut err,
        prowlarr_cli::Input {
            reader: &mut "".as_bytes(),
            is_terminal: false,
        },
    );

    assert_eq!(code, ExitCode::SUCCESS);
    assert_eq!(String::from_utf8(err).unwrap(), "");
    assert_eq!(server.sent().len(), 1);
}
