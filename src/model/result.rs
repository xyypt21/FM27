//! 增长计划、阵容结果和一次轮询的汇总。

use super::{Player, Status};

/// 增长计划的一条：把球员的 CA 写到 `new_ca`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaChange {
    player: Player,
    new_ca: u16,
}

impl CaChange {
    /// 创建一条增长计划。
    pub fn new(player: Player, new_ca: u16) -> Self {
        Self { player, new_ca }
    }

    /// 球员当前数据，写入时用其中的 UID、地址和人员区块偏移定位。
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// 写入后的 CA；总大于写入前的 CA。
    pub fn new_ca(&self) -> u16 {
        self.new_ca
    }
}

/// 阵容表里的一行，对应一个有球员的位置空位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineupRow {
    position: String,
    slot: u16,
    uid: u32,
    name: String,
    age: String,
    expected_ca: u16,
    expected_pa: u16,
}

impl LineupRow {
    /// 创建阵容表的一行。
    pub fn new(
        position: impl Into<String>,
        slot: u16,
        uid: u32,
        name: impl Into<String>,
        age: impl Into<String>,
        expected_ca: u16,
        expected_pa: u16,
    ) -> Self {
        Self {
            position: position.into(),
            slot,
            uid,
            name: name.into(),
            age: age.into(),
            expected_ca,
            expected_pa,
        }
    }

    /// 小写位置键。
    pub fn position(&self) -> &str {
        &self.position
    }

    /// 这个位置里的第几个空位，从 1 开始。
    pub fn slot(&self) -> u16 {
        self.slot
    }

    /// 球员 UID，用来判断球员是否已经在阵容表里。
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// 球员姓名。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 一位小数的年龄。
    pub fn age(&self) -> &str {
        &self.age
    }

    /// 一年后的预期 CA（ECA）。
    pub fn expected_ca(&self) -> u16 {
        self.expected_ca
    }

    /// 预期 PA（EPA）。
    pub fn expected_pa(&self) -> u16 {
        self.expected_pa
    }
}

/// Buy 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyRow {
    position: String,
    score: u16,
}

impl BuyRow {
    /// 创建一个 Buy 行。
    pub fn new(position: impl Into<String>, score: u16) -> Self {
        Self {
            position: position.into(),
            score,
        }
    }

    /// 小写位置键。
    pub fn position(&self) -> &str {
        &self.position
    }

    /// 低于阈值的球员缺口之和，越大越需要补强。
    pub fn score(&self) -> u16 {
        self.score
    }
}

/// Sell 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellRow {
    name: String,
    age: String,
    positions: Vec<String>,
    expected_ca: u16,
    expected_pa: u16,
}

impl SellRow {
    /// 创建一个 Sell 行。
    pub fn new(
        name: impl Into<String>,
        age: impl Into<String>,
        positions: Vec<String>,
        expected_ca: u16,
        expected_pa: u16,
    ) -> Self {
        Self {
            name: name.into(),
            age: age.into(),
            positions,
            expected_ca,
            expected_pa,
        }
    }

    /// 球员姓名。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 一位小数的年龄。
    pub fn age(&self) -> &str {
        &self.age
    }

    /// 能踢的位置。
    pub fn positions(&self) -> &[String] {
        &self.positions
    }

    /// 一年后的预期 CA（ECA）。
    pub fn expected_ca(&self) -> u16 {
        self.expected_ca
    }

    /// 预期 PA（EPA）。
    pub fn expected_pa(&self) -> u16 {
        self.expected_pa
    }
}

/// 一次轮询读到的状态和页面数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    status: Status,
    changes: Vec<CaChange>,
    lines: Vec<LineupRow>,
    buy_threshold: Option<u16>,
    buys: Vec<BuyRow>,
    sells: Vec<SellRow>,
    player_count: usize,
}

impl Report {
    /// 创建一次轮询结果。
    pub(crate) fn new(
        status: Status,
        changes: Vec<CaChange>,
        lines: Vec<LineupRow>,
        buy_threshold: Option<u16>,
        buys: Vec<BuyRow>,
        sells: Vec<SellRow>,
        player_count: usize,
    ) -> Self {
        Self {
            status,
            changes,
            lines,
            buy_threshold,
            buys,
            sells,
            player_count,
        }
    }

    /// 本轮读到的游戏状态。
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// 本月的增长计划。
    pub fn changes(&self) -> &[CaChange] {
        &self.changes
    }

    /// 阵容表行。
    pub fn lines(&self) -> &[LineupRow] {
        &self.lines
    }

    /// Buy 的 EPA 阈值。
    pub fn buy_threshold(&self) -> Option<u16> {
        self.buy_threshold
    }

    /// Buy 的位置补强顺序。
    pub fn buys(&self) -> &[BuyRow] {
        &self.buys
    }

    /// 出售候选。
    pub fn sells(&self) -> &[SellRow] {
        &self.sells
    }

    /// 本轮读到的球员数。
    pub fn player_count(&self) -> usize {
        self.player_count
    }
}
