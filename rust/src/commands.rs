//! 三个桥命令的具体实现。
//!
//! `status` 读取游戏状态，`players` 读取人类经理名单，`write_ca` 逐条写回 CA。
//! 请求解析和响应编码在 [`crate::protocol`]，会话建立和切换在 [`crate::session`]。
//!
//! `write_ca` 的会话切换由 [`crate::bridge`] 负责：这里拿到的会话已经可写，写完整批
//! 后由调用方切回只读。

use fmlibre_core::Session;
use serde_json::{Value, json};

use crate::human::human_team_players;
use crate::players::write_player_ability;
use crate::protocol::CaChange;

/// 读取游戏日期和存档计数；读不到的字段是 null。
pub(crate) fn status(session: &Session) -> Value {
    let game_date = session
        .game_date()
        .map(|date| format!("{:04}-{:02}-{:02}", date.year, date.month, date.day));
    json!({
        "game_date": game_date,
        "loads": session.loads(),
    })
}

/// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
///
/// # Errors
///
/// 读取俱乐部、球队或球员失败，或检测到重复时返回错误。
pub(crate) fn players(session: &Session) -> Result<Value, String> {
    let players = human_team_players(session)?;
    Ok(json!({ "players": players }))
}

/// 逐条写入 CA，单条失败写在独立的 `failed` 里，不影响其他条目。
///
/// 每条都调用 [`write_player_ability`]；单条失败只进入 `failed`，所以整批写入不会
/// 因为某一条失败而中止。
pub(crate) fn write_ca(session: &Session, changes: Vec<CaChange>) -> Value {
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for CaChange { player, new_ca } in changes {
        match write_player_ability(session, &player, new_ca) {
            Ok(()) => written.push(json!({ "uid": player.uid, "new_ca": new_ca })),
            Err(error) => failed.push(json!({ "uid": player.uid, "reason": error })),
        }
    }
    json!({ "written": written, "failed": failed })
}
