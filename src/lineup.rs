//! 阵容表、Buy 顺序和 Sell 候选。
//!
//! 每个位置展开 `2 * 人数 + 2` 行，门将固定 2 行，人数为 0 的位置跳过。
//! 候选来自全部球员，租出的球员除外，按 ECA 降序、同 ECA 按 EPA 降序、再按
//! 姓名升序排列。每个位置的最后一个空位留给 EPA 最高的外卡。
//!
//! [`buy`] 取所有行 EPA 最低的约 20% 作为阈值，低于阈值的行按
//! `阈值 - EPA` 计入位置。 [`sell`] 列出不在阵容表里、年龄达到条件且没有租出的
//! 球员。

use std::collections::HashSet;

use crate::config::Formation;
use crate::growth::Ages;
use crate::model::Player;

/// 门将固定占两个空位。
pub const GK_SLOTS: u16 = 2;

/// Buy 阈值取 EPA 最低的约 20%。
pub const BUY_BOTTOM_PERCENT: usize = 20;

/// 返回这个位置在阵容表里的候选空位数。
///
/// 门将固定 [`GK_SLOTS`]，其余为 `2 * count + 2`。
pub fn slots(position: &str, count: u16) -> u16 {
    if position == "gk" {
        GK_SLOTS
    } else {
        2 * count + 2
    }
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

/// 按阵型填入每个位置排好序的候选。
///
/// 每个位置先用 ECA 填前面的空位，最后一个空位填 EPA 外卡；候选不足时不补
/// 空行。`formation` 在构造时已经校验过，这里不再重复校验。
pub fn build(players: &[Player], formation: &Formation) -> Vec<LineupRow> {
    let mut ranked: Vec<&Player> = players
        .iter()
        .filter(|player| !player.is_loaned_out())
        .collect();
    ranked.sort_by(|left, right| {
        right
            .expected_ca
            .cmp(&left.expected_ca)
            .then_with(|| right.expected_pa.cmp(&left.expected_pa))
            .then_with(|| left.name.cmp(&right.name))
    });

    let mut rows = Vec::new();
    for (position, count) in formation.iter() {
        if count == 0 {
            continue;
        }
        let capacity = usize::from(slots(position, count));
        let eligible: Vec<&Player> = ranked
            .iter()
            .copied()
            .filter(|player| player.plays(position))
            .collect();
        let mut selected: Vec<&Player> = eligible.iter().copied().take(capacity - 1).collect();
        if eligible.len() > selected.len() {
            let chosen: HashSet<u32> = selected.iter().map(|player| player.uid).collect();
            let mut by_epa = eligible.clone();
            by_epa.sort_by(|left, right| {
                right
                    .expected_pa
                    .cmp(&left.expected_pa)
                    .then_with(|| right.expected_ca.cmp(&left.expected_ca))
                    .then_with(|| left.name.cmp(&right.name))
            });
            if let Some(wildcard) = by_epa
                .into_iter()
                .find(|player| !chosen.contains(&player.uid))
            {
                selected.push(wildcard);
            }
        }
        for (index, player) in selected.into_iter().enumerate() {
            rows.push(LineupRow {
                position: position.to_owned(),
                slot: u16::try_from(index + 1).expect("slot fits u16"),
                uid: player.uid,
                name: player.name.clone(),
                age: player.age_text(),
                expected_ca: player.expected_ca,
                expected_pa: player.expected_pa,
            });
        }
    }
    rows
}

/// Buy 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyRow {
    /// 小写位置键。
    pub position: String,
    /// 低于阈值的球员缺口之和，越大越需要补强。
    pub score: u16,
}

/// 按阵容表的 EPA 分布给出各位置的补强顺序。
///
/// 阈值取 EPA 最低的约 20%：把 EPA 从小到大排列，取第
/// `len * BUY_BOTTOM_PERCENT / 100` 个值。EPA 小于阈值的行按 `阈值 - EPA`
/// 计入位置，再按分数从高到低排列；同分保持阵容表里的位置顺序，分数为 0 的
/// 位置不返回。
///
/// # Returns
///
/// `(阈值, 位置行)`；没有阵容行时阈值是 `None`，位置行是空列表。
pub fn buy(rows: &[LineupRow]) -> (Option<u16>, Vec<BuyRow>) {
    if rows.is_empty() {
        return (None, Vec::new());
    }
    let mut epas: Vec<u16> = rows.iter().map(|row| row.expected_pa).collect();
    epas.sort_unstable();
    let threshold = epas[epas.len() * BUY_BOTTOM_PERCENT / 100];
    let mut scores: Vec<(String, u16)> = Vec::new();
    for row in rows {
        let index = match scores
            .iter()
            .position(|(position, _)| *position == row.position)
        {
            Some(index) => index,
            None => {
                scores.push((row.position.clone(), 0));
                scores.len() - 1
            }
        };
        if row.expected_pa < threshold {
            scores[index].1 += threshold - row.expected_pa;
        }
    }
    scores.retain(|(_, score)| *score != 0);
    scores.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    (
        Some(threshold),
        scores
            .into_iter()
            .map(|(position, score)| BuyRow { position, score })
            .collect(),
    )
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

/// 列出不在阵容表里、可以考虑出售的球员。
///
/// 条件是年龄达到 `growth_age`，或者年龄达到 `ninety_age` 且 EPA 低于
/// `threshold`；租出的球员不列出。结果按年龄从大到小排列，同年龄按姓名排列。
pub fn sell(
    players: &[Player],
    rows: &[LineupRow],
    ages: Ages,
    threshold: Option<u16>,
) -> Vec<SellRow> {
    let listed: HashSet<u32> = rows.iter().map(|row| row.uid).collect();
    let (growth_age, ninety_age, _, _) = ages;
    let mut candidates: Vec<&Player> = players
        .iter()
        .filter(|player| !player.is_loaned_out())
        .filter(|player| !listed.contains(&player.uid))
        .filter(|player| {
            i32::from(player.age_tenths) >= growth_age * 10
                || (i32::from(player.age_tenths) >= ninety_age * 10
                    && threshold.is_some_and(|threshold| player.expected_pa < threshold))
        })
        .collect();
    candidates.sort_by(|left, right| {
        right
            .age_tenths
            .cmp(&left.age_tenths)
            .then_with(|| left.name.cmp(&right.name))
    });
    candidates
        .into_iter()
        .map(|player| SellRow {
            name: player.name.clone(),
            age: player.age_text(),
            positions: player.positions.clone(),
            expected_ca: player.expected_ca,
            expected_pa: player.expected_pa,
        })
        .collect()
}
