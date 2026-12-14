//! FM27 的纯 Rust 进程：规则、游戏读写、页面、HTTP 和监视。
//!
//! 目录按职责分层：
//!
//! | 目录 | 内容 | 特点 |
//! | --- | --- | --- |
//! | `model/` | 共享数据结构 | 字段公开，只放校验和增长等行为 |
//! | `rules/` | `config`、`growth`、`lineup`、`monitor` | 纯计算，不读游戏、不做 HTTP |
//! | `game/` | `session` 和读取、写入模块 | 进程读取和 CA 写入 |
//! | `app/` | `controller`、`report`、`watch` | 轮询和写入调度 |
//! | `web/` | `http`、`page`、`state` | 页面、快照和 HTTP |
//!
//! `format` 是不依赖游戏状态的纯格式化。各层模块在下面重新导出，`crate::config`、
//! `crate::state` 等旧路径继续可用。
//!
//! 页面和 Pico CSS 在编译时嵌入，不依赖工作目录；`fm27.json` 放在可执行文件旁边。

pub mod format;
pub mod model;

mod app;
mod game;
mod rules;
mod web;

pub use app::{controller, report, watch};
pub(crate) use game::{ability, club, human, memory, players, session, upstream};
pub use rules::{config, growth, lineup, monitor};
pub use web::{http, page, state};

pub use fmlibre_core::FmDate;
pub use game::session::{Game, WriteResult};
pub use model::{
    ABILITY_MAX, ABILITY_MIN, AGE_MAX, AGE_MIN, BuyRow, CaChange, LineupRow, Player, Report,
    SellRow, Status,
};
pub use rules::config::{
    Config, DEFAULT_AGES, DEFAULT_DELTA, DEFAULT_FORMATION, FORMATION_TOTAL, Formation,
    POSITION_COUNT, POSITIONS, validate_boost,
};
pub use rules::growth::{Ages, ECA_WINDOW_YEARS, EPA_HORIZON_YEARS, forecast, plan, rate};
pub use rules::lineup::{BUY_BOTTOM_PERCENT, GK_SLOTS, build, buy, sell, slots};
pub use rules::monitor::{MonthError, is_loaded, load_changed, month_step};

#[cfg(test)]
mod tests;
