//! 供 Python 等外部程序驱动的 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"connect"}
//! {"cmd":"status"}
//! {"cmd":"human_club"}
//! {"cmd":"players"}
//! {"cmd":"players","include_linked":false}
//! {"cmd":"agreed_moves"}
//! {"cmd":"write_ca","changes":[{"uid":1,"address":0,"shift":0,"ca":100,"new_ca":102}]}
//! {"cmd":"quit"}
//! ```
//!
//! 每个响应是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。
//! `players` 默认包含关联球队（例如 B 队），用 `include_linked` 关闭。
//! 发送 `quit` 或关闭标准输入都会退出。
//!
//! 连接建立后会话只存在于本进程内，调用方不需要也不应该保存游戏地址。
//! 游戏退出或读档切换后，读取会返回错误；调用方重新发送 `connect` 即可。
//! 本程序只做定向读取，不扫描俱乐部、职员或球员总表。

use std::collections::HashSet;
use std::io::{self, BufRead, BufWriter, Write};

use fm27_game_read::{AgreedMove, GameRead, TeamPlayer, connect, date_text};
use fmlibre_core::Session;
use serde::Deserialize;
use serde_json::{Value, json};

/// 一个请求；未知的 `cmd` 由 serde 报错并作为错误响应返回。
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Command {
    Connect,
    Status,
    HumanClub,
    Players {
        #[serde(default = "linked_by_default")]
        include_linked: bool,
    },
    AgreedMoves,
    WriteCa {
        changes: Vec<CaChange>,
    },
    Quit,
}

/// 一次 CA 写入：地址和偏移来自 `players` 的返回，`ca` 是读取时的旧值。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct CaChange {
    uid: u32,
    address: u64,
    shift: u64,
    ca: u16,
    new_ca: u16,
}

fn linked_by_default() -> bool {
    true
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut session: Option<Session> = None;

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let (response, quit) = run(&mut session, &line);
        if writeln!(out, "{response}").and_then(|()| out.flush()).is_err() {
            break;
        }
        if quit {
            break;
        }
    }
}

/// 处理一行请求，返回要写回的响应和是否在写回后退出。
fn run(session: &mut Option<Session>, request: &str) -> (Value, bool) {
    let command = match serde_json::from_str(request) {
        Ok(command) => command,
        Err(error) => return (failure(format!("invalid request: {error}")), false),
    };
    match command {
        Command::Connect => match connect() {
            Ok(connected) => {
                let data = status(Some(&connected));
                *session = Some(connected);
                (success(data), false)
            }
            Err(error) => (failure(error), false),
        },
        Command::Status => (success(status(session.as_ref())), false),
        Command::HumanClub => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match session.human_club() {
                Ok(club) => (success(json!({ "uid": club.uid, "address": club.address })), false),
                Err(error) => (failure(error), false),
            },
        },
        Command::Players { include_linked } => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match players(session, include_linked) {
                Ok(data) => (success(data), false),
                Err(error) => (failure(error), false),
            },
        },
        Command::AgreedMoves => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match session.agreed_moves() {
                Ok(moves) => (success(json!({ "moves": moves.iter().map(move_json).collect::<Vec<_>>() })), false),
                Err(error) => (failure(error.to_string()), false),
            },
        },
        Command::WriteCa { changes } => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match write_ca(session, &changes) {
                Ok(data) => (success(data), false),
                Err(error) => (failure(error), false),
            },
        },
        Command::Quit => (success(Value::Null), true),
    }
}

/// 人类经理的俱乐部、球队和球员；每名球员按 UID 只出现一次。
fn players(session: &Session, include_linked: bool) -> Result<Value, String> {
    let club = session.human_club()?;
    let mut teams = session.team_objects_at(club.address, club.uid).map_err(|error| error.to_string())?;
    if include_linked {
        teams.extend(session.linked_team_addresses(club.address));
    }
    teams.sort_unstable();
    teams.dedup();

    let mut seen = HashSet::new();
    let mut roster = Vec::new();
    for &team in &teams {
        // 单支球队读失败时保持其余阵容可用，和窗口的读取行为一致。
        match session.team_players(team) {
            Ok(list) => {
                for player in list {
                    if seen.insert(player.uid) {
                        roster.push(player_json(&player));
                    }
                }
            }
            Err(error) => eprintln!("could not read team {team:#x}: {error}"),
        }
    }

    Ok(json!({
        "club": { "uid": club.uid, "address": club.address },
        "game_date": session.game_date().map(date_text),
        "teams": teams,
        "players": roster,
    }))
}

fn session_summary(session: &Session) -> Value {
    json!({
        "game_date": session.game_date().map(date_text),
        "loads": session.loads(),
        "writes_allowed": session.writes_allowed(),
    })
}

/// 连接状态；未连接也返回成功，方便调用方轮询。
fn status(session: Option<&Session>) -> Value {
    match session {
        None => json!({ "connected": false }),
        Some(session) => {
            let mut summary = session_summary(session);
            if let Value::Object(map) = &mut summary {
                map.insert("connected".to_owned(), json!(true));
            }
            summary
        }
    }
}

/// 一条已同意的转会或租借，连同球员的全部字段，调用方无需再次读取名单。
fn move_json(moved: &AgreedMove) -> Value {
    json!({
        "uid": moved.uid,
        "name": moved.name,
        "buyer_team": moved.buyer_team,
        "seller_team": moved.seller_team,
        "move_day": moved.move_day.map(date_text),
        "loan": moved.loan,
        "player": player_json(&moved.player),
    })
}

/// 逐条写入 CA：先确认对象仍是同一名球员，再确认 CA 没变，写后回读。
/// 每条独立处理，失败的不影响其他条目，和窗口的结算行为一致。
fn write_ca(session: &Session, changes: &[CaChange]) -> Result<Value, String> {
    if !session.writes_allowed() {
        return Err("the editor cannot write to this build".to_owned());
    }
    let layout = &session.layout.player;
    let u16_at = |address: u64| {
        session.process.read_bytes(address, 2).ok().map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for change in changes {
        let Some(uid_at) = change.address.checked_add(layout.at(layout.uid, change.shift)) else {
            failed.push(json!({ "uid": change.uid, "reason": "address overflow" }));
            continue;
        };
        if session.process.read_u32(uid_at).ok() != Some(change.uid) {
            failed.push(json!({ "uid": change.uid, "reason": "no longer at that address" }));
            continue;
        }
        let Some(at) = change.address.checked_add(layout.at(layout.current_ability, change.shift)) else {
            failed.push(json!({ "uid": change.uid, "reason": "address overflow" }));
            continue;
        };
        if u16_at(at) != Some(change.ca) {
            failed.push(json!({ "uid": change.uid, "reason": "CA changed since the plan" }));
            continue;
        }
        let bytes = change.new_ca.to_le_bytes();
        let written_ok = session.process.write_bytes(at, &bytes).is_ok()
            && session.process.read_bytes(at, 2).is_ok_and(|read| read.as_slice() == bytes);
        if written_ok {
            written.push(json!({ "uid": change.uid, "new_ca": change.new_ca }));
        } else {
            failed.push(json!({ "uid": change.uid, "reason": "write failed" }));
        }
    }
    Ok(json!({ "written": written, "failed": failed }))
}

/// 球员只输出 Python 需要的字段；地址和偏移随球员一起返回，供后续写入使用。
fn player_json(player: &TeamPlayer) -> Value {
    json!({
        "uid": player.uid,
        "name": player.name,
        "date_of_birth": player.date_of_birth.map(date_text),
        "current_ability": player.current_ability,
        "potential_ability": player.potential_ability,
        "transfer_listed": player.transfer_listed,
        "loan_listed": player.loan_listed,
        "positions": player.positions,
        "team": player.team,
        "employer_team": player.employer_team,
        "address": player.address,
        "shift": player.shift,
    })
}

fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

fn not_connected() -> Value {
    failure(r#"not connected; send {"cmd":"connect"} first"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_includes_linked_teams_by_default() {
        let request = r#"{"cmd":"players"}"#;
        assert_eq!(serde_json::from_str::<Command>(request).ok(), Some(Command::Players { include_linked: true }));
    }

    #[test]
    fn players_can_skip_linked_teams() {
        let request = r#"{"cmd":"players","include_linked":false}"#;
        assert_eq!(serde_json::from_str::<Command>(request).ok(), Some(Command::Players { include_linked: false }));
    }

    #[test]
    fn quit_stops_after_answering() {
        let (response, quit) = run(&mut None, r#"{"cmd":"quit"}"#);
        assert!(quit);
        assert_eq!(response["ok"], json!(true));
    }

    #[test]
    fn invalid_json_is_reported_without_quitting() {
        let (response, quit) = run(&mut None, "not json");
        assert!(!quit);
        assert_eq!(response["ok"], json!(false));
        assert!(response["error"].as_str().is_some_and(|text| text.starts_with("invalid request:")));
    }

    #[test]
    fn unknown_command_is_reported() {
        let (response, quit) = run(&mut None, r#"{"cmd":"nope"}"#);
        assert!(!quit);
        assert_eq!(response["ok"], json!(false));
    }

    #[test]
    fn reads_need_a_connection_first() {
        let (response, quit) = run(&mut None, r#"{"cmd":"human_club"}"#);
        assert!(!quit);
        assert_eq!(response["ok"], json!(false));
        assert!(response["error"].as_str().is_some_and(|text| text.contains("not connected")));
    }

    #[test]
    fn status_answers_before_connecting() {
        let (response, quit) = run(&mut None, r#"{"cmd":"status"}"#);
        assert!(!quit);
        assert_eq!(response["ok"], json!(true));
        assert_eq!(response["data"]["connected"], json!(false));
    }

    #[test]
    fn moves_and_writes_need_a_connection_first() {
        for request in [r#"{"cmd":"agreed_moves"}"#, r#"{"cmd":"write_ca","changes":[]}"#] {
            let (response, quit) = run(&mut None, request);
            assert!(!quit);
            assert_eq!(response["ok"], json!(false));
            assert!(response["error"].as_str().is_some_and(|text| text.contains("not connected")));
        }
    }

    #[test]
    fn a_ca_change_reads_all_the_fields_the_bridge_needs() {
        let request = r#"{"cmd":"write_ca","changes":[{"uid":7,"address":4096,"shift":8,"ca":100,"new_ca":102}]}"#;
        let Some(Command::WriteCa { changes }) = serde_json::from_str::<Command>(request).ok() else {
            panic!("the request should parse as a CA write");
        };
        assert_eq!(changes.len(), 1);
        assert_eq!((changes[0].uid, changes[0].address, changes[0].shift), (7, 4096, 8));
        assert_eq!((changes[0].ca, changes[0].new_ca), (100, 102));
    }
}
