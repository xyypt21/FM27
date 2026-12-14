//! 增长计划、阵容结果和一次轮询的汇总。

use super::{Player, Status};

/// 增长计划的一条：把球员的 CA 写到 `new_ca`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaChange {
    /// 球员当前数据，写入时用其中的 `uid`、`address` 和 `kind` 定位。
    pub player: Player,
    /// 写入后的 CA；总大于写入前的 CA。
    pub new_ca: u16,
}

/// 阵容表里的一行，对应一个有球员的位置空位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineupRow {
    /// 小写位置键。
    pub position: String,
    /// 这个位置里的第几个空位，从 1 开始。
    pub slot: u16,
    /// 球员 UID，用来判断球员是否已经在阵容表里。
    pub uid: u32,
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: u16,
    /// 预期 PA（EPA）。
    pub expected_pa: u16,
}

/// Buy 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyRow {
    /// 小写位置键。
    pub position: String,
    /// 低于阈值的球员缺口之和，越大越需要补强。
    pub score: u16,
}

/// Sell 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellRow {
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 能踢的位置。
    pub positions: Vec<String>,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: u16,
    /// 预期 PA（EPA）。
    pub expected_pa: u16,
}

/// 一次轮询读到的状态和页面数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// 本轮读到的游戏状态。
    pub status: Status,
    /// 本月的增长计划。
    pub changes: Vec<CaChange>,
    /// 阵容表行。
    pub lines: Vec<LineupRow>,
    /// Buy 的 EPA 阈值。
    pub buy_threshold: Option<u16>,
    /// Buy 的位置补强顺序。
    pub buys: Vec<BuyRow>,
    /// 出售候选。
    pub sells: Vec<SellRow>,
    /// 本轮读到的球员数。
    pub player_count: usize,
}
