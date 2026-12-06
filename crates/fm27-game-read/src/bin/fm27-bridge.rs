//! 供 Python 等外部程序驱动的 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"connect"}
//! {"cmd":"human_club"}
//! {"cmd":"players"}
//! {"cmd":"players","include_linked":false}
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

use fm27_game_read::{GameRead, TeamPlayer, connect, date_text};
use fmlibre_core::Session;
use serde::Deserialize;
use serde_json::{Value, json};

/// 一个请求；未知的 `cmd` 由 serde 报错并作为错误响应返回。
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Command {
    Connect,
    HumanClub,
    Players {
        #[serde(default = "linked_by_default")]
        include_linked: bool,
    },
    Quit,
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
                let data = session_summary(&connected);
                *session = Some(connected);
                (success(data), false)
            }
            Err(error) => (failure(error), false),
        },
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
}
