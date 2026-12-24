//! Hermetic `prowlarr-mcp` processes: no inherited environment or host
//! configuration.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a missing test binary or failed setup must fail the test"
)]

use std::ffi::OsString;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::thread::JoinHandle;

use serde_json::Value;
use tempfile::NamedTempFile;

/// The coverage tools' profile path, which a child must inherit for its
/// coverage data to be collected; `None` outside a coverage run.
fn profile_file() -> Option<OsString> {
    std::env::var_os("LLVM_PROFILE_FILE")
}

/// The server binary with an empty environment, except the coverage
/// profile path.
pub(crate) fn command() -> assert_cmd::Command {
    let mut command = assert_cmd::Command::cargo_bin("prowlarr-mcp").expect("binary exists");
    command.env_clear();
    if let Some(profile) = profile_file() {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// [`command`] as a [`std::process::Command`], for tests that talk to the
/// server while it runs.
pub(crate) fn spawnable() -> std::process::Command {
    let mut command = std::process::Command::new(assert_cmd::cargo::cargo_bin!("prowlarr-mcp"));
    command.env_clear();
    if let Some(profile) = profile_file() {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// A config file holding `contents`, removed when dropped.
pub(crate) fn config_file(contents: &str) -> NamedTempFile {
    let mut file = NamedTempFile::new().expect("temp file");
    file.write_all(contents.as_bytes()).expect("config written");
    file
}

/// A base URL on a local port that answers one HTTP request with `200` and
/// the JSON `body`, and a handle that yields the request head once the client
/// has read the answer.
pub(crate) fn answer_one_request(body: &Value) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let body = body.to_string();
    let handle = std::thread::spawn(move || {
        let (connection, _peer) = listener.accept().unwrap();
        let mut reader = BufReader::new(connection);
        let mut head = String::new();
        while reader.read_line(&mut head).unwrap() > 2 {}
        // Read the body too: closing with unread data would reset the
        // connection under the client.
        let length = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .map_or(0, |(_, value)| value.trim().parse().unwrap());
        reader.read_exact(&mut vec![0_u8; length]).unwrap();
        let mut stream = reader.into_inner();
        write!(
            stream,
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
             content-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        // Wait for the client to close so the answer is read in full.
        drop(stream.read(&mut [0_u8; 1]));
        head
    });
    (url, handle)
}
