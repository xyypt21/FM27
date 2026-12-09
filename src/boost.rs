//! 按年龄给人类经理执教球队的年轻球员增加 CA。

use fmlibre_core::Session;

use crate::players::write_current_ability;
use crate::squad::human_team_players;
use crate::{check_ability, check_age};

/// 年龄上限；百分比固定，超过 `growth_age` 的球员不改。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityAges {
    /// 23 岁及以下可以增加 CA。
    pub growth_age: u16,
    /// 21 岁及以下最多到 PA 的 90%。
    pub ninety_age: u16,
    /// 19 岁及以下最多到 PA 的 80%。
    pub eighty_age: u16,
    /// 17 岁及以下最多到 PA 的 70%。
    pub seventy_age: u16,
}

impl AbilityAges {
    /// 返回这个年龄的 CA 上限；`age` 是十分之一年，超过 `growth_age` 返回 `None`。
    fn ceiling(self, age: u16, potential: u16) -> Option<u16> {
        let percent = if age <= self.seventy_age * 10 {
            70
        } else if age <= self.eighty_age * 10 {
            80
        } else if age <= self.ninety_age * 10 {
            90
        } else if age <= self.growth_age * 10 {
            100
        } else {
            return None;
        };
        Some(potential * percent / 100)
    }
}

/// 一次校验增 CA 的全部参数：`delta` 在 `1..=200`，四个年龄都在 `1..=100` 岁，
/// 且满足 `seventy <= eighty <= ninety <= growth`。通过后原样返回年龄档。
pub fn validate_boost(delta: u16, ages: AbilityAges) -> Result<AbilityAges, String> {
    check_ability(delta)?;
    for age in [
        ages.growth_age,
        ages.ninety_age,
        ages.eighty_age,
        ages.seventy_age,
    ] {
        check_age(age.saturating_mul(10))?;
    }
    if ages.seventy_age <= ages.eighty_age
        && ages.eighty_age <= ages.ninety_age
        && ages.ninety_age <= ages.growth_age
    {
        Ok(ages)
    } else {
        Err(format!(
            "age limits must satisfy seventy <= eighty <= ninety <= growth, got {}/{}/{}/{}",
            ages.seventy_age, ages.eighty_age, ages.ninety_age, ages.growth_age
        ))
    }
}

/// 单个球员的预计划变更：加 CA 后的结果，不写入。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedChange {
    /// 球员 UID，用于和名单对应。
    pub uid: u32,
    /// 球员姓名。
    pub name: String,
    /// 球员对象地址；写回 CA 时使用，只在当前进程内有效。
    pub address: u64,
    /// 年龄，单位十分之一年。
    pub age: u16,
    /// 当前 CA。
    pub current_ability: u16,
    /// 预计写入的 CA。
    pub new_ca: u16,
    /// PA，用于上限计算。
    pub potential_ability: u16,
}

/// 计算本轮会改哪些球员、改到多少，不写入游戏内存。
///
/// 复用 `validate_boost` 校验参数，复用 `human_team_players` 遍历名单。
/// 只返回 `new_ca > current_ability` 的条目，达到上限的球员不会出现。
pub fn plan_human_team_abilities(
    session: &Session,
    delta: u16,
    ages: AbilityAges,
) -> Result<Vec<PlannedChange>, String> {
    validate_boost(delta, ages)?;

    let mut changes = Vec::new();
    for player in human_team_players(session)? {
        let Some(ceiling) = ages.ceiling(player.age, player.potential_ability) else {
            continue;
        };
        let after = player.current_ability.saturating_add(delta).min(ceiling);
        if after > player.current_ability {
            changes.push(PlannedChange {
                uid: player.uid,
                name: player.name.clone(),
                address: player.address,
                age: player.age,
                current_ability: player.current_ability,
                new_ca: after,
                potential_ability: player.potential_ability,
            });
        }
    }
    Ok(changes)
}

/// 把人类经理执教的所有 23 岁及以下球员的 CA 增加 `delta`，按年龄限制不超过 PA 的固定比例。
///
/// `delta` 是 `1..=200` 的整数。`ages` 可以调整各年龄上限，百分比固定。`session` 必须以读写方式打开，
/// 见 [`connect_writable`](crate::connect_writable)。返回实际改动的球员数。
pub fn boost_human_team_abilities(
    session: &Session,
    delta: u16,
    ages: AbilityAges,
) -> Result<usize, String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    let changes = plan_human_team_abilities(session, delta, ages)?;
    for change in &changes {
        write_current_ability(session, change.address, change.new_ca)?;
    }
    Ok(changes.len())
}

#[cfg(test)]
mod tests;
