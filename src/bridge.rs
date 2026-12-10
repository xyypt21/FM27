//! 供 Python 等外部程序驱动的 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"connect"}
//! {"cmd":"connect","writable":false}
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"plan","delta":2,"ages":{"growth_age":23,"ninety_age":21,"eighty_age":19,"seventy_age":17}}
//! {"cmd":"boost","delta":2,"ages":{"growth_age":23,"ninety_age":21,"eighty_age":19,"seventy_age":17}}
//! {"cmd":"write_ca","changes":[{"uid":1,"address":4096,"ca":100,"new_ca":102}]}
//! {"cmd":"quit"}
//! ```
//!
//! 每个响应是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。
//! 发送 `quit` 或关闭标准输入都会退出。
//!
//! 连接建立后会话只存在于本进程内；游戏退出或读档切换后读取会返回错误，
//! 调用方重新发送 `connect` 即可。只做定向读取和 CA 写入，不扫描总表。

use std::io::{self, BufRead, BufWriter, Write};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    AbilityAges, PlannedChange, Player, Session, boost_human_team_abilities, connect,
    connect_writable, game_status, human_team_players, plan_human_team_abilities,
    write_player_ability,
};

/// 运行桥的主循环，直到收到 `quit` 或标准输入关闭。
pub fn run_bridge() {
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
        if writeln!(out, "{response}")
            .and_then(|()| out.flush())
            .is_err()
        {
            break;
        }
        if quit {
            break;
        }
    }
}

/// 一个请求；未知的 `cmd` 由 serde 报错并作为错误响应返回。
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum Command {
    Connect {
        #[serde(default = "writable_by_default")]
        writable: bool,
    },
    Status,
    Players,
    Plan {
        delta: u16,
        ages: Ages,
    },
    Boost {
        delta: u16,
        ages: Ages,
    },
    WriteCa {
        changes: Vec<CaChange>,
    },
    Quit,
}

/// 桥协议里的四个年龄档位。
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
struct Ages {
    growth_age: u16,
    ninety_age: u16,
    eighty_age: u16,
    seventy_age: u16,
}

impl From<Ages> for AbilityAges {
    fn from(ages: Ages) -> Self {
        Self {
            growth_age: ages.growth_age,
            ninety_age: ages.ninety_age,
            eighty_age: ages.eighty_age,
            seventy_age: ages.seventy_age,
        }
    }
}

/// 一次 CA 写入：地址和 UID 来自 `players` 的返回，`ca` 是读取时的旧值。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
struct CaChange {
    uid: u32,
    address: u64,
    ca: u16,
    new_ca: u16,
}

fn writable_by_default() -> bool {
    true
}

/// 处理一行请求，返回要写回的响应和是否在写回后退出。
fn run(session: &mut Option<Session>, request: &str) -> (Value, bool) {
    let command = match serde_json::from_str(request) {
        Ok(command) => command,
        Err(error) => return (failure(format!("invalid request: {error}")), false),
    };
    match command {
        Command::Connect { writable } => {
            let connected = if writable {
                connect_writable()
            } else {
                connect()
            };
            match connected {
                Ok(connected) => {
                    let data = status(Some(&connected));
                    *session = Some(connected);
                    (success(data), false)
                }
                Err(error) => (failure(error), false),
            }
        }
        Command::Status => (success(status(session.as_ref())), false),
        Command::Players => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match players(session) {
                Ok(data) => (success(data), false),
                Err(error) => (failure(error), false),
            },
        },
        Command::Plan { delta, ages } => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match plan(session, delta, ages) {
                Ok(data) => (success(data), false),
                Err(error) => (failure(error), false),
            },
        },
        Command::Boost { delta, ages } => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match boost(session, delta, ages) {
                Ok(data) => (success(data), false),
                Err(error) => (failure(error), false),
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

/// 连接状态；未连接也返回成功，方便调用方轮询。
fn status(session: Option<&Session>) -> Value {
    match session {
        None => json!({ "connected": false }),
        Some(session) => {
            let status = game_status(session);
            json!({
                "connected": true,
                "game_date": status.game_date,
                "loads": status.loads,
                "writable": status.writable,
            })
        }
    }
}

/// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
fn players(session: &Session) -> Result<Value, String> {
    let players = human_team_players(session)?;
    Ok(json!({
        "players": players.iter().map(player_json).collect::<Vec<_>>(),
    }))
}

/// 只计算本轮会改哪些球员，不写入。
fn plan(session: &Session, delta: u16, ages: Ages) -> Result<Value, String> {
    let changes = plan_human_team_abilities(session, delta, ages.into())?;
    Ok(json!({
        "changes": changes.iter().map(change_json).collect::<Vec<_>>(),
    }))
}

/// 按年龄档位和 PA 比例写入 CA，返回改动的球员数。
fn boost(session: &Session, delta: u16, ages: Ages) -> Result<Value, String> {
    let changed = boost_human_team_abilities(session, delta, ages.into())?;
    Ok(json!({ "changed": changed }))
}

/// 逐条写入 CA：先确认对象仍是同一名球员，再确认 CA 没变，写在独立的 `failed` 里。
fn write_ca(session: &Session, changes: &[CaChange]) -> Result<Value, String> {
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for change in changes {
        match write_player_ability(
            session,
            change.address,
            change.uid,
            change.ca,
            change.new_ca,
        ) {
            Ok(()) => written.push(json!({ "uid": change.uid, "new_ca": change.new_ca })),
            Err(error) => failed.push(json!({ "uid": change.uid, "reason": error })),
        }
    }
    Ok(json!({ "written": written, "failed": failed }))
}

fn player_json(player: &Player) -> Value {
    json!({
        "uid": player.uid,
        "name": player.name,
        "address": player.address,
        "age": player.age,
        "current_ability": player.current_ability,
        "potential_ability": player.potential_ability,
    })
}

fn change_json(change: &PlannedChange) -> Value {
    json!({
        "uid": change.uid,
        "name": change.name,
        "address": change.address,
        "age": change.age,
        "current_ability": change.current_ability,
        "new_ca": change.new_ca,
        "potential_ability": change.potential_ability,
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
mod tests;
