//! 桥的请求类型；未知的 `cmd` 由 serde 报错并作为错误响应返回。

use serde::Deserialize;

use fm27_read::Player;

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
    pub(crate) player: Player,
    pub(crate) new_ca: u16,
}

fn writable_by_default() -> bool {
    false
}
