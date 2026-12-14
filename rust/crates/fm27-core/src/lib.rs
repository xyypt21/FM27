//! FM27 的纯规则层，不读游戏内存，也不做 HTTP。
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`config`] | `delta`、四个年龄档、阵型、默认值、校验和 `fm27.json` 读写 |
//! | [`growth`] | 最终上限、EPA、ECA、增长计划 |
//! | [`lineup`] | 阵容表、Buy 顺序和 Sell 候选 |
//! | [`monitor`] | 读档判断、月份前进和存档切换 |
//! | [`model`] | `Status`、`Player`、`CaChange` 和租借方向 |
//!
//! 这里的规则与 `python/fm27` 的旧实现逐项对应，测试用同一批数据对拍；后续
//! 游戏读写和网页端都只调用这一层，不再各自实现一份。

pub mod config;
pub mod growth;
pub mod lineup;
pub mod model;
pub mod monitor;

pub use config::{
    ABILITY_MAX, ABILITY_MIN, AGE_MAX, AGE_MIN, Config, ConfigError, DEFAULT_AGES, DEFAULT_DELTA,
    DEFAULT_FORMATION, FORMATION_TOTAL, Formation, POSITION_COUNT, POSITIONS, validate_boost,
};
pub use growth::{Ages, ECA_WINDOW_YEARS, EPA_HORIZON_YEARS, forecast, plan, rate};
pub use lineup::{
    BUY_BOTTOM_PERCENT, BuyRow, GK_SLOTS, LineupRow, SellRow, build, buy, sell, slots,
};
pub use model::{CaChange, Loan, Player, Status};
pub use monitor::{MonthError, is_loaded, load_changed, month_step};
