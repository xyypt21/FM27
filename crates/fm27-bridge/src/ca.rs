//! 逐条写入 CA；单条失败不影响其他条目。

use serde_json::{Value, json};

use fm27_read::{Session, write_player_ability};

use crate::command::CaChange;

/// 逐条写入 CA，单条失败写在独立的 `failed` 里。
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
