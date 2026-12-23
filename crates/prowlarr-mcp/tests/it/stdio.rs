//! The real binary serving MCP over standard input and output.

use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::time::Duration;

use crate::common::{config_file, spawnable};

/// The number of tools the server advertises outside read-only mode.
const TOOL_COUNT: usize = 47;

#[test]
fn the_binary_lists_every_tool_over_stdio_and_exits_when_stdin_closes() {
    // Listing tools makes no request, so the base URL is never contacted.
    let config = config_file("base_url = \"http://127.0.0.1:9\"\napi_key = \"test-key\"\n");
    let mut child = spawnable()
        .arg("--config")
        .arg(config.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let mut stdin = child.stdin.take().unwrap();
    for message in [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    ] {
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
            }
        }
        // Standard output closed: the server has exited.
        drop(sender.send(serde_json::Value::Null));
    });
    let reply = receiver.recv_timeout(Duration::from_secs(30));
    drop(stdin);
    let exited = receiver.recv_timeout(Duration::from_secs(30));
    if exited.is_err() {
        drop(child.kill());
    }
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);

    let reply = reply.unwrap_or_else(|_| panic!("no tools/list reply; stderr: {stderr}"));
    assert_eq!(
        reply["result"]["tools"].as_array().map(Vec::len),
        Some(TOOL_COUNT),
        "{reply}"
    );
    assert_eq!(
        exited.ok(),
        Some(serde_json::Value::Null),
        "the server outlived its stdin; stderr: {stderr}"
    );
    assert!(
        output.status.success(),
        "{:?}; stderr: {stderr}",
        output.status
    );
}
