//! The server speaks MCP over stdio: initialize, the tool list, and a tool call that reports a missing game as a tool
//! error (not a crash). Uses a port nothing listens on.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn initialize_list_and_call_without_a_game() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ok-game-mcp"))
        .env("OK_CONTROL_PORT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut send = |v: Value| writeln!(stdin, "{v}").unwrap();
    let mut read = || -> Value {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    send(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}}));
    assert_eq!(read()["result"]["serverInfo"]["name"], "ok-game");
    send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let tools = read()["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    for name in ["game_launch", "game_state", "game_talk", "game_key", "game_goto", "game_screenshot", "game_exec", "game_trace_start"] {
        assert!(tools.iter().any(|t| t == name), "{name} missing");
    }
    send(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "game_state", "arguments": {}}}));
    let r = read();
    assert_eq!(r["result"]["isError"], true);
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("control channel is not up"));
    drop(stdin);
    child.kill().ok();
}

/// An action-dispatched tool's own fields must reach the game, not be refused on the way in: `reader_call`
/// with `path` and `index` gets as far as "there is no card reader", never "reader_call does not take path".
/// Plus: the tool list declares those bags open (`additionalProperties`), which is what keeps a client from
/// dropping them before the server ever sees them.
#[test]
fn an_actions_own_fields_reach_the_game() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ok-game-mcp"))
        .env("OK_CONTROL_PORT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut send = |v: Value| writeln!(stdin, "{v}").unwrap();
    let mut read = || -> Value {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str(&line).unwrap()
    };
    send(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "test", "version": "0"}}}));
    read();
    send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
    send(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}));
    let tools = read()["result"]["tools"].clone();
    let tool = |name: &str| tools.as_array().unwrap().iter().find(|t| t["name"] == name).cloned().unwrap();
    for name in ["reader_call", "mod_call"] {
        let schema = tool(name)["inputSchema"].clone();
        assert_eq!(schema["additionalProperties"], json!(true), "{name} must declare its action's fields open");
    }
    assert_eq!(tool("game_call")["inputSchema"]["properties"]["body"]["additionalProperties"], json!(true));
    // The call itself: an action plus the fields that action takes.
    send(json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "reader_call",
        "arguments": {"action": "open", "path": "C:/nowhere/card.png", "index": 3}}}));
    let r = read();
    let text = r["result"]["content"][0]["text"].as_str().unwrap().to_string();
    assert_eq!(r["result"]["isError"], true, "{text}");
    assert!(!text.contains("does not take"), "the action's own fields were refused on the way in: {text}");
    assert!(text.contains("no_reader") || text.contains("not_ready"), "expected no card reader, got: {text}");
    drop(stdin);
    child.kill().ok();
}
