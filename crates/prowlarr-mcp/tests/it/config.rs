//! Configuration errors are reported at load, the same way the CLI reports
//! them: one `<binary>: <message>` line on stderr and exit status 1.
//!
//! The CLI's `tests/config.rs` pins the same message text for the same inputs.

#![expect(
    clippy::unwrap_used,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::io::{BufRead, BufReader, Read as _, Write};
use std::net::TcpListener;
use std::process::Stdio;
use std::time::Duration;

use crate::common::{command, config_file, spawnable};

/// Runs the server with only `envs` set and `config` as the config file,
/// returning its exit code and stderr. A config error exits before the stdio
/// transport starts; empty stdin keeps any other run from hanging.
fn run(config: &str, envs: &[(&str, &str)], args: &[&str]) -> (Option<i32>, String) {
    let file = config_file(config);
    let mut command = command();
    command
        .env("NO_COLOR", "1")
        .arg("--config")
        .arg(file.path())
        .args(args)
        .write_stdin("");
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().unwrap();
    (
        output.status.code(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn malformed_confirm_destructive_env_fails_with_a_typed_error() {
    let (code, stderr) = run(
        "api_key = \"test-key\"\n",
        &[("PROWLARR_MCP_CONFIRM_DESTRUCTIVE", "maybe")],
        &[],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr-mcp: configuration error: invalid PROWLARR_MCP_CONFIRM_DESTRUCTIVE: \
         expected auto, require or off (case-insensitive, trimmed)\n"
    );
}

#[test]
fn malformed_timeout_env_fails_with_the_cli_message() {
    let (code, stderr) = run(
        "api_key = \"test-key\"\n",
        &[("PROWLARR_HTTP_TIMEOUT_SECS", "3O")],
        &[],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr-mcp: configuration error: invalid PROWLARR_HTTP_TIMEOUT_SECS: \
         expected a non-negative whole number\n"
    );
}

#[test]
fn base_url_with_user_info_in_the_file_fails_at_load_without_echoing_it() {
    let (code, stderr) = run(
        "base_url = \"http://sentinel-user:sentinel-pass@127.0.0.1:9\"\napi_key = \"test-key\"\n",
        &[],
        &[],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr-mcp: configuration error: base URL must not contain username or password userinfo\n"
    );
}

#[test]
fn non_http_base_url_flag_fails_before_the_server_starts() {
    let (code, stderr) = run(
        "api_key = \"test-key\"\n",
        &[],
        &["--base-url", "ftp://127.0.0.1:9"],
    );
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr-mcp: configuration error: base URL must be an HTTP(S) URL that can host API routes\n"
    );
}

#[test]
fn whitespace_only_api_key_in_the_file_fails_with_the_cli_message() {
    let (code, stderr) = run("api_key = \"   \"\n", &[], &[]);
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr-mcp: configuration error: API key must not be empty\n"
    );
}

#[test]
fn no_api_key_configured_fails_with_the_cli_message() {
    let (code, stderr) = run("", &[], &[]);
    assert_eq!(code, Some(1), "stderr: {stderr}");
    assert_eq!(
        stderr,
        "prowlarr-mcp: no API key configured; set PROWLARR_API_KEY, PROWLARR_API_KEY_FILE, \
         --api-key, or api_key in config.toml\n"
    );
}

const MCP_SESSION: [&str; 3] = [
    r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}"#,
    r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
    r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"prowlarr_get_system_status","arguments":{}}}"#,
];

/// Accepts one HTTP request on a loopback port, answers it with `{}`, and
/// yields the request head. Only the head matters here, so this stands in for
/// a mock server.
fn answer_one_request() -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let (connection, _peer) = listener.accept().unwrap();
        let mut reader = BufReader::new(connection);
        let mut head = String::new();
        while reader.read_line(&mut head).unwrap() > 2 {}
        let mut stream = reader.into_inner();
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\
                  content-length: 2\r\nconnection: close\r\n\r\n{}",
            )
            .unwrap();
        // Wait for the client to close so the answer is read in full.
        drop(stream.read(&mut [0_u8; 1]));
        head
    });
    (url, handle)
}

#[test]
fn flags_win_without_opening_or_parsing_lower_layers() {
    let (url, request) = answer_one_request();
    let config = config_file("api_key = \"from-toml\"\napi_key_file = \"/nonexistent/toml-key\"\n");
    let mut child = spawnable()
        .env("NO_COLOR", "1")
        .env("PROWLARR_API_KEY_FILE", "/nonexistent/env-key")
        .env("PROWLARR_BASE_URL", "not a url")
        .arg("--config")
        .arg(config.path())
        .args(["--api-key", "K", "--base-url", &url])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    for message in MCP_SESSION {
        writeln!(stdin, "{message}").unwrap();
    }
    stdin.flush().unwrap();

    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let reply: serde_json::Value = serde_json::from_str(&line).unwrap_or_default();
            if reply["id"] == 2 {
                drop(sender.send(reply));
                return;
            }
        }
    });
    let reply = receiver.recv_timeout(Duration::from_secs(30));
    // Closing stdin ends the stdio transport, so the server exits.
    drop(stdin);
    let output = child.wait_with_output().unwrap();

    let reply = reply.unwrap_or_else(|_| {
        panic!(
            "no tools/call reply; stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    assert_eq!(reply["result"]["isError"], false, "{reply}");
    let head = request.join().unwrap().to_ascii_lowercase();
    assert!(head.starts_with("get /api/v1/system/status "), "{head}");
    assert!(head.contains("\r\nx-api-key: k\r\n"), "{head}");
}
