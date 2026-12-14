//! FM27 的纯 Rust 进程：规则、游戏读写、页面、HTTP 和监视。
//!
//! 规则层：`config`、`growth`、`lineup`、`monitor`、`model`，只做纯计算，不读游戏、不做
//! HTTP。游戏层：`session` 是对外入口，`ability`、`club`、`human`、`memory`、`players`
//! 和 `upstream` 负责进程读取和 CA 写入。应用层：`controller`、`http`、`page`、`report`、
//! `state`、`watch` 和 `main` 负责页面、轮询和写入调度。
//!
//! 页面和 Pico CSS 在编译时嵌入，不依赖工作目录；`fm27.json` 放在可执行文件旁边。

pub mod config;
pub mod controller;
pub mod format;
pub mod growth;
pub mod http;
pub mod lineup;
pub mod model;
pub mod monitor;
pub mod page;
pub mod report;
pub mod state;
pub mod watch;

mod ability;
mod club;
mod human;
mod memory;
mod players;
mod session;
mod upstream;

pub use config::{
    Config, DEFAULT_AGES, DEFAULT_DELTA, DEFAULT_FORMATION, FORMATION_TOTAL, Formation,
    POSITION_COUNT, POSITIONS, validate_boost,
};
pub use fmlibre_core::FmDate;
pub use growth::{Ages, ECA_WINDOW_YEARS, EPA_HORIZON_YEARS, forecast, plan, rate};
pub use lineup::{BUY_BOTTOM_PERCENT, GK_SLOTS, build, buy, sell, slots};
pub use model::{
    ABILITY_MAX, ABILITY_MIN, AGE_MAX, AGE_MIN, BuyRow, CaChange, LineupRow, Player, Report,
    SellRow, Status,
};
pub use monitor::{MonthError, is_loaded, load_changed, month_step};
pub use session::{Game, WriteResult};

#[cfg(test)]
mod tests;
