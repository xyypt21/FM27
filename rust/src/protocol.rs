//! 请求和响应的 JSON 形状。
//!
//! 请求是一行一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{...},"new_ca":102}]}
//! ```
//!
//! 响应固定是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。请求不是合法
//! JSON、`cmd` 未知或字段缺失时返回错误响应，桥继续等待下一行。
//!
//! 这里只负责形状和编解码，不执行命令；命令实现在 [`crate::commands`]。

use serde::Deserialize;
use serde_json::{Value, json};

use crate::players::Player;

/// 一行请求里的命令，用 JSON 的 `cmd` 字段区分。
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub(crate) enum Command {
    /// 读取游戏日期和存档计数。
    Status,
    /// 读取人类经理控制的所有球员。
    Players,
    /// 逐条写回调用方算好的 CA。
    WriteCa {
        /// 每条写入的球员和目标 CA。
        changes: Vec<CaChange>,
    },
}

/// 一次 CA 写入：完整的球员读取结果和要写的新 CA。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct CaChange {
    /// 完整的球员读取结果；写入时使用其中的地址、偏移和 UID。
    pub(crate) player: Player,
    /// 调用方算好的目标 CA，必须在 `1..=200` 且不高于 PA。
    pub(crate) new_ca: u16,
}

/// 把一行请求解析成命令。
///
/// # Errors
///
/// 请求不是合法 JSON、`cmd` 缺失或未知、字段类型不对时，返回已经编码好的错误响应。
pub(crate) fn parse(request: &str) -> Result<Command, Value> {
    serde_json::from_str(request).map_err(|error| failure(format!("invalid request: {error}")))
}

/// 编码成功响应。
pub(crate) fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

/// 编码错误响应。
pub(crate) fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}
