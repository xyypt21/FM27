//! 供 Python 等外部程序驱动的 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"connect"}
//! {"cmd":"connect","writable":false}
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{"uid":1,"name":"A B","address":4096,"kind":0,"age":245,"current_ability":100,"potential_ability":120},"new_ca":102}]}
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

use fm27_read::{
    Player, Session, connect, connect_writable, game_status, human_team_players,
    write_player_ability,
};

/// 运行桥的主循环，直到收到 `quit` 或标准输入关闭。
pub(crate) fn run_bridge() {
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
pub(crate) enum Command {
    Connect {
        #[serde(default = "writable_by_default")]
        writable: bool,
    },
    Status,
    Players,
    WriteCa {
        changes: Vec<CaChange>,
    },
    Quit,
}

/// 一次 CA 写入：完整的球员读取结果和要写的新 CA。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct CaChange {
    pub(crate) player: CaPlayer,
    pub(crate) new_ca: u16,
}

/// 桥协议里的球员字段；以后写入需要更多字段时直接从这里加。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct CaPlayer {
    pub(crate) uid: u32,
    pub(crate) name: String,
    pub(crate) address: u64,
    pub(crate) kind: u64,
    pub(crate) age: u16,
    pub(crate) current_ability: u16,
    pub(crate) potential_ability: u16,
}

impl From<CaPlayer> for Player {
    fn from(value: CaPlayer) -> Self {
        Self {
            name: value.name,
            uid: value.uid,
            address: value.address,
            kind: Some(value.kind),
            age: value.age,
            current_ability: value.current_ability,
            potential_ability: value.potential_ability,
        }
    }
}

fn writable_by_default() -> bool {
    true
}

/// 处理一行请求，返回要写回的响应和是否在写回后退出。
pub(crate) fn run(session: &mut Option<Session>, request: &str) -> (Value, bool) {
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
        Command::WriteCa { changes } => match session.as_ref() {
            None => (not_connected(), false),
            Some(session) => match write_ca(session, changes) {
                Ok(data) => (success(data), false),
                Err(error) => (failure(error), false),
            },
        },
        Command::Quit => (success(Value::Null), true),
    }
}

/// 连接状态；未连接也返回成功，方便调用方轮询。
pub(crate) fn status(session: Option<&Session>) -> Value {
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

/// 逐条写入 CA，单条失败写在独立的 `failed` 里，不影响其他条目。
fn write_ca(session: &Session, changes: Vec<CaChange>) -> Result<Value, String> {
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for change in changes {
        let player = Player::from(change.player);
        match write_player_ability(session, &player, change.new_ca) {
            Ok(()) => written.push(json!({ "uid": player.uid, "new_ca": change.new_ca })),
            Err(error) => failed.push(json!({ "uid": player.uid, "reason": error })),
        }
    }
    Ok(json!({ "written": written, "failed": failed }))
}

fn player_json(player: &Player) -> Value {
    json!({
        "uid": player.uid,
        "name": player.name,
        "address": player.address,
        "kind": player.kind,
        "age": player.age,
        "current_ability": player.current_ability,
        "potential_ability": player.potential_ability,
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
