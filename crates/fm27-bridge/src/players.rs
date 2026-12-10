//! 读取人类经理控制球队的球员名单。

use serde_json::{Value, json};

use fm27_read::{Session, human_team_players};

/// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
pub(crate) fn players(session: &Session) -> Result<Value, String> {
    let players = human_team_players(session)?;
    Ok(json!({ "players": players }))
}
