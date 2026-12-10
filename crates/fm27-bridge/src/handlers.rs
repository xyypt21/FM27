//! `status`、`players` 和 `write_ca` 三个命令的处理。

use serde_json::{Value, json};

use fm27_read::{Session, game_status, human_team_players, write_player_ability};

use crate::command::CaChange;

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
