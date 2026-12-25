//! In-process runs against an in-memory Prowlarr, and hermetic spawns of the
//! real binary.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a missing test binary, fixture or failed setup must fail the test"
)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::ops::{RangeFrom, RangeInclusive};
use std::process::ExitCode;
use std::thread::JoinHandle;

use predicates::{Predicate, PredicateBoxExt};
use prowlarr_core::testing::{InMemory, PreparedBody, PreparedRequest};
use prowlarr_core::{Method, ProwlarrClient, SecretString};

/// The `prowlarr` binary with no inherited environment except the coverage
/// profile path, so a coverage run still collects the child's data, and
/// `SystemRoot`, without which Windows opens no socket.
pub(crate) fn spawn_std() -> std::process::Command {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin!("prowlarr"));
    command.env_clear();
    for name in ["LLVM_PROFILE_FILE", "SystemRoot"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
}

/// [`spawn_std`] with `assert_cmd`'s assertions.
pub(crate) fn spawn() -> assert_cmd::Command {
    assert_cmd::Command::from_std(spawn_std())
}

/// The shared fixture `tests/fixtures/v1/<name>.json` at the workspace root,
/// parsed.
pub(crate) fn fixture(name: &str) -> serde_json::Value {
    let path = format!(
        "{}/../../tests/fixtures/v1/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
    serde_json::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// A base URL on a local port nothing listens on, so every request fails to
/// connect without leaving the machine.
///
/// Port 1 is privileged, so no other test can take it. A port that is bound
/// but not listening would not do: macOS lets such a connection time out
/// instead of refusing it.
pub(crate) fn unreachable_url() -> String {
    "http://127.0.0.1:1".to_string()
}

/// A base URL on a local port that accepts one HTTP request and answers it
/// with `200` and the JSON `body`, and a handle that yields the request head
/// (request line and headers) once the client has read the answer.
///
/// The in-memory Prowlarr never sees the headers a spawned binary sends or
/// lets it succeed; this stands in for a mock server where that matters.
pub(crate) fn answer_one_request(body: &serde_json::Value) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port binds");
    let url = format!(
        "http://{}",
        listener.local_addr().expect("a bound port has an address")
    );
    let body = body.to_string();
    let handle = std::thread::spawn(move || {
        let (connection, _peer) = listener.accept().expect("the client connects");
        let mut reader = BufReader::new(connection);
        let mut head = String::new();
        while reader.read_line(&mut head).expect("the request head reads") > 2 {}
        // Read the body too: closing with unread data would reset the
        // connection under the client.
        let length = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .map_or(0, |(_, value)| value.trim().parse().expect("a body length"));
        reader
            .read_exact(&mut vec![0_u8; length])
            .expect("the request body reads");
        let mut stream = reader.into_inner();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .expect("the answer is written");
        // Wait for the client to close so the answer is read in full.
        drop(stream.read(&mut [0_u8; 1]));
        head
    });
    (url, handle)
}

/// A Prowlarr that answers from memory and checks, when dropped, that each
/// expected request arrived the expected number of times.
#[derive(Default)]
pub(crate) struct Prowlarr {
    memory: InMemory,
    expectations: RefCell<Vec<Expectation>>,
}

struct Expectation {
    method: Method,
    path: String,
    body: Option<serde_json::Value>,
    query: Option<Vec<(String, String)>>,
    times: (usize, Option<usize>),
}

impl Prowlarr {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Starts a response to `method` requests for the concrete `path`, such
    /// as `/api/v1/indexer/7`.
    pub(crate) fn on(&self, method: Method, path: &str) -> Mock<'_> {
        Mock {
            server: self,
            method,
            path: path.to_owned(),
            body: None,
            query: None,
        }
    }

    /// A command line run with `--yes`, so destructive commands do not ask;
    /// the gate has its own tests.
    pub(crate) fn command(&self) -> Cli {
        let mut cli = self.bare_command();
        cli.args.push("--yes".into());
        cli
    }

    /// A command line run exactly as given.
    pub(crate) fn bare_command(&self) -> Cli {
        Cli {
            memory: self.memory.clone(),
            args: Vec::new(),
            stdin: String::new(),
            is_terminal: false,
        }
    }

    /// A client whose requests this server answers.
    pub(crate) fn client(&self) -> ProwlarrClient {
        client_over(self.memory.clone())
    }

    /// Every request received so far, in order.
    pub(crate) fn requests(&self) -> Vec<PreparedRequest> {
        self.memory.requests()
    }

    /// The method and path of every request received so far, in order.
    pub(crate) fn sent(&self) -> Vec<(String, String)> {
        self.requests()
            .into_iter()
            .map(|request| (request.method.to_string(), request.path))
            .collect()
    }
}

impl Drop for Prowlarr {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        let requests = self.memory.requests();
        for expectation in self.expectations.get_mut().iter() {
            let count = requests
                .iter()
                .filter(|request| {
                    request.method == expectation.method
                        && request.path == expectation.path
                        && expectation
                            .body
                            .as_ref()
                            .is_none_or(|body| json_body(request).as_ref() == Some(body))
                        && expectation
                            .query
                            .as_ref()
                            .is_none_or(|query| request.query == *query)
                })
                .count();
            let (min, max) = expectation.times;
            assert!(
                count >= min && max.is_none_or(|max| count <= max),
                "{} {} (query {:?}, body {:?}) was requested {count} times, expected {:?}; \
                 received {:?}",
                expectation.method,
                expectation.path,
                expectation.query,
                expectation.body,
                expectation.times,
                requests,
            );
        }
    }
}

fn client_over(memory: InMemory) -> ProwlarrClient {
    ProwlarrClient::builder()
        .api_key(SecretString::from("test-key"))
        .transport(memory)
        .build()
        .expect("test client builds")
}

/// The JSON body `request` sent, if any.
pub(crate) fn json_body(request: &PreparedRequest) -> Option<serde_json::Value> {
    if let PreparedBody::Json(bytes) = &request.body {
        Some(serde_json::from_slice(bytes).expect("a JSON body parses"))
    } else {
        None
    }
}

/// A response being set up on a [`Prowlarr`].
pub(crate) struct Mock<'server> {
    server: &'server Prowlarr,
    method: Method,
    path: String,
    body: Option<serde_json::Value>,
    query: Option<Vec<(String, String)>>,
}

impl<'server> Mock<'server> {
    /// Counts only requests whose query pairs are exactly `query`, in order.
    pub(crate) fn query(mut self, query: &[(&str, &str)]) -> Self {
        self.query = Some(
            query
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        );
        self
    }

    /// Counts only requests whose JSON body equals `body`.
    pub(crate) fn body_json(mut self, body: serde_json::Value) -> Self {
        self.body = Some(body);
        self
    }

    /// Answers with `status` and the JSON `body`.
    pub(crate) fn json(self, status: u16, body: &serde_json::Value) -> Mounted<'server> {
        self.text(status, body.to_string())
    }

    /// Answers with `status` and `body` as it is.
    pub(crate) fn text(self, status: u16, body: impl Into<String>) -> Mounted<'server> {
        self.server.memory.respond(
            self.method.clone(),
            template(&self.path),
            status,
            body.into(),
        );
        Mounted(self)
    }

    /// Answers with `status` and no body.
    pub(crate) fn empty(self, status: u16) -> Mounted<'server> {
        self.text(status, "")
    }
}

/// A queued response, which may also expect a number of requests.
pub(crate) struct Mounted<'server>(Mock<'server>);

impl Mounted<'_> {
    /// Expects `times` matching requests by the time the server is dropped.
    pub(crate) fn expect(self, times: impl Times) {
        let Mock {
            server,
            method,
            path,
            body,
            query,
        } = self.0;
        server.expectations.borrow_mut().push(Expectation {
            method,
            path,
            body,
            query,
            times: times.bounds(),
        });
    }
}

/// A number of requests, exact or a range.
pub(crate) trait Times {
    fn bounds(self) -> (usize, Option<usize>);
}

impl Times for (usize, Option<usize>) {
    fn bounds(self) -> (usize, Option<usize>) {
        self
    }
}

impl Times for usize {
    fn bounds(self) -> (usize, Option<usize>) {
        (self, Some(self))
    }
}

impl Times for RangeInclusive<usize> {
    fn bounds(self) -> (usize, Option<usize>) {
        (*self.start(), Some(*self.end()))
    }
}

impl Times for RangeFrom<usize> {
    fn bounds(self) -> (usize, Option<usize>) {
        (self.start, None)
    }
}

/// The route template core uses for the concrete `path`: numeric segments
/// are `{id}`, an action's name is `{name}` and a log file's is `{filename}`.
fn template(path: &str) -> &'static str {
    let segments: Vec<&str> = path.split('/').collect();
    let template: Vec<&str> = segments
        .iter()
        .enumerate()
        .map(|(index, segment)| {
            let before = |back: usize| {
                index
                    .checked_sub(back)
                    .and_then(|at| segments.get(at))
                    .copied()
            };
            if segment.parse::<i64>().is_ok() {
                "{id}"
            } else if before(1) == Some("action") {
                "{name}"
            } else if (before(1) == Some("file") && *segment != "update")
                || (before(1) == Some("update") && before(2) == Some("file"))
            {
                "{filename}"
            } else {
                segment
            }
        })
        .collect();
    // InMemory keys responses by `&'static str`; a test leaks a few bytes.
    Box::leak(template.join("/").into_boxed_str())
}

/// A command line to run in-process.
pub(crate) struct Cli {
    memory: InMemory,
    args: Vec<OsString>,
    stdin: String,
    is_terminal: bool,
}

impl Cli {
    pub(crate) fn arg(&mut self, arg: impl Into<OsString>) -> &mut Self {
        self.args.push(arg.into());
        self
    }

    pub(crate) fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: Into<OsString>,
    {
        self.args.extend(args.into_iter().map(Into::into));
        self
    }

    /// Puts `stdin` on standard input.
    pub(crate) fn write_stdin(&mut self, stdin: impl Into<String>) -> &mut Self {
        self.stdin = stdin.into();
        self
    }

    /// Makes standard input a terminal.
    pub(crate) fn terminal(&mut self) -> &mut Self {
        self.is_terminal = true;
        self
    }

    /// Runs the command line and returns its exit code and output.
    pub(crate) fn output(&mut self) -> Output {
        self.assert().get_output()
    }

    /// Runs the command line and returns what it returned and wrote.
    pub(crate) fn assert(&mut self) -> Run {
        let client = client_over(self.memory.clone());
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = prowlarr_cli::run_with_client(
            std::iter::once(OsString::from("prowlarr")).chain(self.args.iter().cloned()),
            client,
            &mut out,
            &mut err,
            prowlarr_cli::Input {
                reader: &mut self.stdin.as_bytes(),
                is_terminal: self.is_terminal,
            },
        );
        Run {
            code,
            out: String::from_utf8(out).expect("stdout is UTF-8"),
            err: String::from_utf8(err).expect("stderr is UTF-8"),
        }
    }
}

/// A command line run with no Prowlarr behind it: every request fails.
pub(crate) fn cli() -> Cli {
    Prowlarr::new().bare_command()
}

/// What one in-process run returned and wrote.
#[derive(Debug)]
pub(crate) struct Run {
    pub(crate) code: ExitCode,
    pub(crate) out: String,
    pub(crate) err: String,
}

impl Run {
    pub(crate) fn success(self) -> Self {
        self.code(0)
    }

    pub(crate) fn code(self, code: u8) -> Self {
        assert_eq!(self.code, ExitCode::from(code), "{self:#?}");
        self
    }

    pub(crate) fn stdout(self, expected: impl Predicate<str> + Send + Sync + 'static) -> Self {
        assert!(expected.boxed().eval(&self.out), "stdout: {self:#?}");
        self
    }

    pub(crate) fn stderr(self, expected: impl Predicate<str> + Send + Sync + 'static) -> Self {
        assert!(expected.boxed().eval(&self.err), "stderr: {self:#?}");
        self
    }

    /// The bytes the run wrote.
    pub(crate) fn get_output(&self) -> Output {
        Output {
            status: Status(self.code),
            stdout: self.out.clone().into_bytes(),
            stderr: self.err.clone().into_bytes(),
        }
    }
}

/// The exit code of a [`Run`].
pub(crate) struct Status(ExitCode);

impl Status {
    pub(crate) fn success(&self) -> bool {
        self.0 == ExitCode::SUCCESS
    }
}

/// The exit code of a [`Run`] and the bytes it wrote to each stream.
pub(crate) struct Output {
    pub(crate) status: Status,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}
