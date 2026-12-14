//! 共享数据类型：游戏状态、球员、增长计划、阵容结果和轮询结果。
//!
//! 字段全部私有，通过构造函数、访问方法和受控的更新方法使用，避免调用方拼出字段
//! 之间不一致的对象。按职责分成三个子模块：
//!
//! | 模块 | 内容 |
//! | --- | --- |
//! | `status` | [`Status`] 和只在内部使用的日期 |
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
