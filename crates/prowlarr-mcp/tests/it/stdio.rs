//! The real binary serving MCP over standard input and output.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a failed setup step or assertion must fail the test"
)]

use std::io::{BufRead, BufReader, Read as _, Write};
use std::net::TcpListener;
use std::process::Stdio;
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{Value, json};

use crate::common::{config_file, spawnable};

/// The number of tools the server advertises outside read-only mode.
const TOOL_COUNT: usize = 47;

/// The `id` of the request whose reply [`converse`] returns.
const REQUEST_ID: u64 = 2;

/// What a finished server left behind.
struct Finished {
    /// The reply to the request [`REQUEST_ID`].
    reply: Value,
    stderr: String,
}

/// The request [`REQUEST_ID`], calling `method` with `params`.
fn request(method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": REQUEST_ID, "method": method, "params": params})
}

/// Starts the server with `config` and `args`, initializes it, sends it
/// `messages`, waits for the reply to [`REQUEST_ID`], closes its standard
/// input, and checks that it then exits successfully.
fn converse(config: &str, args: &[&str], messages: &[Value]) -> Finished {
    let config = config_file(config);
    let mut child = spawnable()
        .env("NO_COLOR", "1")
        .arg("--config")
        .arg(config.path())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    let handshake = [
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "smoke", "version": "0"}
        }}),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    ];
    for message in handshake.iter().chain(messages) {
        writeln!(stdin, "{message}").unwrap();
    }
    stdin.flush().unwrap();

    let stdout = child.stdout.take().unwrap();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let reply: Value = serde_json::from_str(&line).unwrap_or_default();
            if reply["id"] == REQUEST_ID {
                drop(sender.send(reply));
            }
        }
        // Standard output closed: the server has exited.
        drop(sender.send(Value::Null));
    });
    let reply = receiver.recv_timeout(Duration::from_secs(30));
    drop(stdin);
    let exited = receiver.recv_timeout(Duration::from_secs(30));
    if exited.is_err() {
        drop(child.kill());
    }
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

    let reply = reply.unwrap_or_else(|_| panic!("no reply; stderr: {stderr}"));
    assert_eq!(
        exited.ok(),
        Some(Value::Null),
        "the server outlived its stdin; stderr: {stderr}"
    );
    assert!(
        output.status.success(),
        "{:?}; stderr: {stderr}",
        output.status
    );
    Finished { reply, stderr }
}

/// A base URL on a local port that answers one HTTP request with `200` and
/// the JSON `body`, and a handle that finishes once the client has read it.
fn answer_one_request(body: &Value) -> (String, JoinHandle<()>) {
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
    });
    (url, handle)
}

#[test]
fn the_binary_lists_every_tool_over_stdio_and_exits_when_stdin_closes() {
    // Listing tools makes no request, so the base URL is never contacted.
    let finished = converse(
        "base_url = \"http://127.0.0.1:9\"\napi_key = \"test-key\"\n",
        &[],
        &[request("tools/list", &json!({}))],
    );

    assert_eq!(
        finished.reply["result"]["tools"].as_array().map(Vec::len),
        Some(TOOL_COUNT),
        "{}",
        finished.reply
    );
}

#[test]
fn no_secret_reaches_the_log_at_the_highest_verbosity() {
    const API_KEY: &str = "stdio-sentinel-api-key";
    const SENT: &str = "stdio-sentinel-sent-password";
    const RETURNED: &str = "stdio-sentinel-returned-cookie";
    let (url, answered) = answer_one_request(&json!({
        "id": 7,
        "name": "Tracker",
        "fields": [{"name": "cookie", "privacy": "normal", "value": RETURNED}]
    }));

    let finished = converse(
        &format!("base_url = \"{url}\"\napi_key = \"{API_KEY}\"\n"),
        &["-vvvv"],
        &[request(
            "tools/call",
            &json!({"name": "prowlarr_update_provider", "arguments": {
                "kind": "indexer",
                "id": 7,
                "body": {"id": 7, "name": "Tracker", "fields": [
                    {"name": "password", "privacy": "password", "value": SENT}
                ]}
            }}),
        )],
    );

    // Checked before waiting for the request, which a failed call never sends.
    let reply = finished.reply.to_string();
    assert!(reply.contains(RETURNED), "{reply}");
    answered.join().unwrap();
    // Both this workspace and the MCP library were logging.
    let stderr = finished.stderr;
    assert!(stderr.contains("request completed"), "{stderr}");
    assert!(stderr.contains("Service started as server"), "{stderr}");
    for secret in [API_KEY, SENT, RETURNED] {
        assert!(!stderr.contains(secret), "{secret} was logged: {stderr}");
    }
}

#[test]
fn a_malformed_message_never_reaches_the_log() {
    const SENT: &str = "stdio-sentinel-malformed-password";

    let finished = converse(
        "base_url = \"http://127.0.0.1:9\"\napi_key = \"test-key\"\n",
        &["-vvvv"],
        &[
            // `params` must be an object, so the library cannot parse this.
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": SENT}),
            request("tools/list", &json!({})),
        ],
    );

    assert!(
        !finished.stderr.contains(SENT),
        "stderr: {}",
        finished.stderr
    );
}
