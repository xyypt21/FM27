use serde_json::json;

use super::{CaChange, Command, run, status};

fn parse(request: serde_json::Value) -> Command {
    serde_json::from_value(request).expect("request should parse")
}

#[test]
fn parses_every_command() {
    assert_eq!(
        parse(json!({ "cmd": "connect" })),
        Command::Connect { writable: true }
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
            { "uid": 1, "address": 4096, "ca": 100, "new_ca": 102 },
        ],
    }));
    assert_eq!(
        command,
        Command::WriteCa {
            changes: vec![CaChange {
                uid: 1,
                address: 4096,
                ca: 100,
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
