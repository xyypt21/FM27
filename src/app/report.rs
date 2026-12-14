//! 一轮读取结果：状态、增长计划、阵容、Buy 和 Sell。
//!
//! 这里只组合 [`crate`] 的纯函数，不读游戏也不写 CA。读取层把球员交进来，
//! 页面层再把 [`Report`] 转成快照。

use crate::model::Report;
use crate::{Config, Player, Status, build, buy, plan, rate, sell};

impl Report {
    /// 未读档时的空结果。
    pub fn empty(status: Status) -> Self {
        Self {
            status,
            changes: Vec::new(),
            lines: Vec::new(),
            buy_threshold: None,
            buys: Vec::new(),
            sells: Vec::new(),
            player_count: 0,
        }
    }

    /// 用当前配置读取球员，算出增长计划、阵容、Buy 和 Sell。
    ///
    /// 每名球员的 forecast 只算一次；计划、阵容、Buy 和 Sell 共用同一批结果。
    pub fn from_players(status: Status, players: &[Player], config: &Config) -> Self {
        let rated = rate(players, config.delta(), config.ages());
        let rows = build(&rated, config.formation());
        let (buy_threshold, buys) = buy(&rows);
        let sells = sell(&rated, &rows, config.ages(), buy_threshold);
        Self {
            status,
            changes: plan(&rated, config.delta()),
            lines: rows,
            buy_threshold,
            buys,
            sells,
            player_count: rated.len(),
        }
    }
}
