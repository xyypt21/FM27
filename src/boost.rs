//! 按年龄给人类经理执教球队的年轻球员增加 CA。

use fmlibre_core::Session;

use crate::players::{read_player, write_current_ability};
use crate::squad::human_team_objects;

/// 年龄上限；百分比固定，超过 `growth_age` 的球员不改。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityAges {
    /// 23 岁及以下可以增加 CA。
    pub growth_age: u8,
    /// 21 岁及以下最多到 PA 的 90%。
    pub ninety_age: u8,
    /// 19 岁及以下最多到 PA 的 80%。
    pub eighty_age: u8,
    /// 17 岁及以下最多到 PA 的 70%。
    pub seventy_age: u8,
}

impl AbilityAges {
    /// 返回这个年龄的 CA 上限；`age` 是十分之一年，超过 `growth_age` 返回 `None`。
    fn ceiling(self, age: u32, potential: u16) -> Option<u16> {
        let percent = if age <= u32::from(self.seventy_age) * 10 {
            70
        } else if age <= u32::from(self.eighty_age) * 10 {
            80
        } else if age <= u32::from(self.ninety_age) * 10 {
            90
        } else if age <= u32::from(self.growth_age) * 10 {
            100
        } else {
            return None;
        };
        Some((u32::from(potential) * percent / 100) as u16)
    }

    /// 校验四个年龄都在 `1..=100`，且满足 `seventy <= eighty <= ninety <= growth`。
    pub fn validate(self) -> Result<Self, String> {
        for (label, age) in [
            ("growth", self.growth_age),
            ("ninety", self.ninety_age),
            ("eighty", self.eighty_age),
            ("seventy", self.seventy_age),
        ] {
            if !(1..=100).contains(&age) {
                return Err(format!("{label} age {age} is outside 1..=100"));
            }
        }
        if self.seventy_age <= self.eighty_age
            && self.eighty_age <= self.ninety_age
            && self.ninety_age <= self.growth_age
        {
            Ok(self)
        } else {
            Err(format!(
                "age limits must satisfy seventy <= eighty <= ninety <= growth, got {}/{}/{}/{}",
                self.seventy_age, self.eighty_age, self.ninety_age, self.growth_age
            ))
        }
    }
}

/// 校验 CA 增量：`delta` 必须在 `1..=200`。
fn validate_delta(delta: u16) -> Result<(), String> {
    if (1..=200).contains(&delta) {
        Ok(())
    } else {
        Err(format!("delta {delta} is outside 1..=200"))
    }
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
    validate_delta(delta)?;
    let ages = ages.validate()?;

    let mut changed = 0;
    for object in human_team_objects(session)? {
        let player = read_player(session, object)?;
        let Some(ceiling) = ages.ceiling(player.age, player.potential_ability) else {
            continue;
        };
        let before = i32::from(player.current_ability);
        let after = (before + i32::from(delta))
            .min(i32::from(ceiling))
            .max(before) as u16;
        if after != player.current_ability {
            write_current_ability(session, object, after)?;
            changed += 1;
        }
    }
    Ok(changed)
}

#[cfg(test)]
mod tests;
