//! `fm27-bridge` 的协议解析测试，对应 `command.rs`、`bridge.rs` 和 `handlers.rs`。

use serde_json::json;

use fm27_read::Player;

use crate::bridge::run;
use crate::command::{CaChange, Command};
use crate::handlers::status;

fn parse(request: serde_json::Value) -> Command {
    serde_json::from_value(request).expect("request should parse")
}

fn player() -> Player {
    Player {
        name: "A B".to_owned(),
        uid: 1,
        address: 4096,
        kind: Some(0),
        age: 245,
        current_ability: 100,
        potential_ability: 120,
    }
}

#[test]
fn parses_every_command() {
    assert_eq!(
        parse(json!({ "cmd": "connect" })),
        Command::Connect { writable: false }
    );
    assert_eq!(
        parse(json!({ "cmd": "connect", "writable": false })),
        Command::Connect { writable: false }
    );
    assert_eq!(parse(json!({ "cmd": "status" })), Command::Status);
    assert_eq!(parse(json!({ "cmd": "players" })), Command::Players);
    assert_eq!(parse(json!({ "cmd": "quit" })), Command::Quit);
}

#[test]
fn parses_ca_changes() {
    let command = parse(json!({
        "cmd": "write_ca",
        "changes": [
            {
                "player": {
                    "uid": 1,
                    "name": "A B",
                    "address": 4096,
                    "kind": 0,
                    "age": 245,
                    "current_ability": 100,
                    "potential_ability": 120,
                },
                "new_ca": 102,
            },
        ],
    }));
    assert_eq!(
        command,
        Command::WriteCa {
            changes: vec![CaChange {
                player: player(),
                new_ca: 102,
            }],
        }
    );
}

#[test]
fn rejects_an_unknown_command() {
    assert!(serde_json::from_value::<Command>(json!({ "cmd": "nope" })).is_err());
}

#[test]
fn reports_an_invalid_request() {
    let mut session = None;
    let (response, quit) = run(&mut session, "not json");
    assert_eq!(response["ok"], json!(false));
    assert!(response["error"].as_str().is_some());
    assert!(!quit);
}

#[test]
fn quit_stops_the_loop() {
    let mut session = None;
    let (response, quit) = run(&mut session, r#"{"cmd":"quit"}"#);
    assert_eq!(response["ok"], json!(true));
    assert!(quit);
}

#[test]
fn status_works_without_a_connection() {
    assert_eq!(status(None), json!({ "connected": false }));
}

#[test]
fn reads_require_a_connection() {
    let mut session = None;
    let (response, quit) = run(&mut session, r#"{"cmd":"players"}"#);
    assert_eq!(response["ok"], json!(false));
    assert!(response["error"].as_str().is_some());
    assert!(!quit);
}
