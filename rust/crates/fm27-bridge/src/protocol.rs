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
//! 这里只负责形状和编解码，不执行命令；命令实现在 [`crate::commands`]，游戏读写由
//! `fm27-game` 提供。线上的 [`Player`] 是桥自己的类型，和规则层的
//! [`fm27_core::Player`] 通过 `From` 互转。

use fm27_core::Loan as CoreLoan;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
    pub(crate) new_ca: i32,
}

/// 球员的租借方向，和 Python 端一致。
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Loan {
    /// 从其他俱乐部租入。
    In,
    /// 租出到其他俱乐部。
    Out,
}

/// 线上球员对象。
///
/// 这是 Python `Player` 的 JSON 形状，只包含桥读出的字段；增长规则追加的 `ceiling`、
/// `expected_pa` 和 `expected_ca` 不经过桥。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Player {
    /// 名和姓用空格连接。
    pub(crate) name: String,
    /// 游戏里的球员 UID。
    pub(crate) uid: u32,
    /// 球员对象地址；只在当前进程内有效。
    pub(crate) address: u64,
    /// 人员区块偏移：普通球员是 `0`，球员兼教练是 `0xF8`。
    pub(crate) kind: Option<u64>,
    /// 年龄，单位十分之一年。
    pub(crate) age: u16,
    /// 当前能力 CA。
    pub(crate) current_ability: u16,
    /// 潜在能力 PA。
    pub(crate) potential_ability: u16,
    /// 能踢的位置，评分至少 `PLAYABLE_RATING`，按评分从高到低。
    #[serde(default)]
    pub(crate) positions: Vec<String>,
    /// 租借方向；不是租借时为 `None`。
    #[serde(default)]
    pub(crate) loan: Option<Loan>,
}

impl From<&fm27_core::Player> for Player {
    fn from(player: &fm27_core::Player) -> Self {
        Self {
            name: player.name.clone(),
            uid: player.uid,
            address: player.address,
            kind: player.kind,
            age: u16::try_from(player.age).unwrap_or_default(),
            current_ability: u16::try_from(player.current_ability).unwrap_or_default(),
            potential_ability: u16::try_from(player.potential_ability).unwrap_or_default(),
            positions: player.positions.clone(),
            loan: player.loan.map(|loan| match loan {
                CoreLoan::In => Loan::In,
                CoreLoan::Out => Loan::Out,
            }),
        }
    }
}

impl From<Player> for fm27_core::Player {
    fn from(player: Player) -> Self {
        Self {
            uid: player.uid,
            name: player.name,
            address: player.address,
            kind: player.kind,
            age: i32::from(player.age),
            current_ability: i32::from(player.current_ability),
            potential_ability: i32::from(player.potential_ability),
            positions: player.positions,
            loan: player.loan.map(|loan| match loan {
                Loan::In => CoreLoan::In,
                Loan::Out => CoreLoan::Out,
            }),
            ceiling: 0,
            expected_pa: 0,
            expected_ca: 0,
        }
    }
}

impl From<CaChange> for fm27_core::CaChange {
    fn from(change: CaChange) -> Self {
        Self {
            player: change.player.into(),
            new_ca: change.new_ca,
        }
    }
}

/// 编码成功响应。
pub(crate) fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

/// 编码错误响应。
pub(crate) fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}
