//! 三个桥命令的具体实现。
//!
//! `status` 读取游戏状态，`players` 读取人类经理名单，`write_ca` 逐条写回 CA。
//! 请求解析和响应编码在 [`crate::protocol`]，游戏读写由 `fm27-game` 提供。
//!
//! `write_ca` 的会话切换由 [`crate::server`] 负责：这里拿到的会话已经可写，写完整批
//! 后由调用方切回只读。

use fm27_game::Game;
use serde_json::{Value, json};

use crate::protocol::{CaChange, Player};

/// 读取游戏日期和存档计数；读不到的字段是 null。
pub(crate) fn status(game: &Game) -> Value {
    let status = game.status();
    json!({
        "game_date": status.game_date,
        "loads": status.loads,
    })
}

/// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
///
/// # Errors
///
/// 读取俱乐部、球队或球员失败，或检测到重复时返回错误。
pub(crate) fn players(game: &Game) -> Result<Value, String> {
    let players: Vec<Player> = game.players()?.iter().map(Player::from).collect();
    Ok(json!({ "players": players }))
}

/// 逐条写入 CA，单条失败写在独立的 `failed` 里，不影响其他条目。
///
/// 每条都调用 [`fm27_game::Game::write_ca`]；单条失败只进入 `failed`，所以整批写入
/// 不会因为某一条失败而中止。
pub(crate) fn write_ca(game: &Game, changes: Vec<CaChange>) -> Value {
    let changes: Vec<fm27_core::CaChange> = changes.into_iter().map(Into::into).collect();
    let result = game.write_ca(&changes);
    let written: Vec<Value> = result
        .written
        .into_iter()
        .map(|(uid, new_ca)| json!({ "uid": uid, "new_ca": new_ca }))
        .collect();
    let failed: Vec<Value> = result
        .failed
        .into_iter()
        .map(|(uid, reason)| json!({ "uid": uid, "reason": reason }))
        .collect();
    json!({ "written": written, "failed": failed })
}
