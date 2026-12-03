//! FM27 工具共用的规则：每月 CA 增长、年龄上限，以及阵容深度报告。
//!
//! 这里不读取游戏，也不打开窗口。窗口把读到的数据转换成 [`squad::Candidate`]，模型返回谁会增长、
//! 阵容如何填充，因此两个窗口遵循同一套规则，规则本身也能脱离 FM27 单独测试。

pub mod date;
pub mod settings;
pub mod squad;

pub use date::{Ymd, age_tenths_on};
pub use settings::{
    CapRule, DEFAULT_FORMATION, GrowthSettings, formation_path, growth_cap, growth_target, load_formation,
    load_settings, month_key, save_formation, save_settings, settings_path, update_settings,
};
pub use squad::{
    Candidate, FilledSquad, PositionLine, Sale, SquadEntry, build_squad, counts_from_map, depth_quotas, formation_text,
    parse_formation, position_counts, predict_aca, predict_apa, prepare,
};
