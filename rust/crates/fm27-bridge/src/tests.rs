//! 桥的协议测试，不需要游戏。

use serde_json::json;

use crate::protocol::{CaChange, Command, Player, failure};

fn parse_command(request: serde_json::Value) -> Command {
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
        positions: Vec::new(),
        loan: None,
    }
}

#[test]
fn parses_every_command() {
    assert_eq!(parse_command(json!({ "cmd": "status" })), Command::Status);
    assert_eq!(parse_command(json!({ "cmd": "players" })), Command::Players);
}

#[test]
fn parses_ca_changes() {
    let command = parse_command(json!({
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
fn encodes_an_error_response() {
    let response = failure("invalid request");
    assert_eq!(response["ok"], json!(false));
    assert_eq!(response["error"], json!("invalid request"));
}
