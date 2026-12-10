//! 连接状态；未连接也返回成功，方便调用方轮询。

use serde_json::{Value, json};

use fm27_read::{Session, game_status};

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
