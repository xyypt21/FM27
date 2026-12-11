//! 桥的请求类型、命令处理和响应封装。
//!
//! 请求用 `cmd` 选择 `status`、`players` 或 `write_ca`；每个响应固定是
//! `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。

use fmlibre_core::Session;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::ability::write_player_ability;
use crate::human::human_team_players;
use crate::players::Player;
use crate::session::game_status;

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub(crate) enum Command {
    Status,
    Players,
    WriteCa { changes: Vec<CaChange> },
}

/// 一次 CA 写入：完整的球员读取结果和要写的新 CA。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct CaChange {
    pub(crate) player: Player,
    pub(crate) new_ca: u16,
}

/// 会话状态；没有会话时日期和存档数都是 null。
pub(crate) fn status(session: Option<&Session>) -> Value {
    match session {
        None => json!({ "game_date": null, "loads": null }),
        Some(session) => {
            let status = game_status(session);
            json!({
                "game_date": status.game_date,
                "loads": status.loads,
            })
        }
    }
}

/// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
pub(crate) fn players(session: &Session) -> Result<Value, String> {
    let players = human_team_players(session)?;
    Ok(json!({ "players": players }))
}

/// 逐条写入 CA，单条失败写在独立的 `failed` 里，不影响其他条目。
pub(crate) fn write_ca(session: &Session, changes: Vec<CaChange>) -> Result<Value, String> {
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for CaChange { player, new_ca } in changes {
        match write_player_ability(session, &player, new_ca) {
            Ok(()) => written.push(json!({ "uid": player.uid, "new_ca": new_ca })),
            Err(error) => failed.push(json!({ "uid": player.uid, "reason": error })),
        }
    }
    Ok(json!({ "written": written, "failed": failed }))
}

pub(crate) fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

pub(crate) fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

pub(crate) fn not_connected() -> Value {
    failure("the bridge has no game session; start the bridge again")
}
