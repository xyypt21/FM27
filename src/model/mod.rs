//! 共享数据类型：游戏状态、球员、增长计划、阵容结果和轮询结果。
//!
//! 字段全部公开，直接构造和读取；只有需要计算或校验的行为才保留方法。按职责分成
//! 三个子模块：
//!
//! | 模块 | 内容 |
//! | --- | --- |
//! | `status` | [`Status`] 和日期格式化 |
//! | `player` | [`Player`] |
//! | `result` | [`CaChange`]、[`LineupRow`]、[`BuyRow`]、[`SellRow`] 和 [`Report`] |
//!
//! `growth` 在读取后给 [`Player`] 补上 `ceiling`、`expected_pa` 和 `expected_ca`，
//! `plan` 再把需要写入的球员变成 [`CaChange`]；`lineup` 和 `report` 只负责填充结果
//! 结构。

/// CA、PA 和单次 CA 增量的下限。
pub const ABILITY_MIN: u16 = 1;

/// CA、PA 和单次 CA 增量的上限。
pub const ABILITY_MAX: u16 = 200;

/// 年龄下限，单位整年。
pub const AGE_MIN: u16 = 1;

/// 年龄上限，单位整年。
pub const AGE_MAX: u16 = 100;

mod player;
mod result;
mod status;

pub use player::Player;
pub use result::{BuyRow, CaChange, LineupRow, Report, SellRow};
pub use status::Status;
pub(crate) use status::format_date;
