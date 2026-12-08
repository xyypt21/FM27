//! 按年龄给人类经理执教球队的年轻球员增加 CA。

use fmlibre_core::{FmDate, Session};

use crate::players::{read_player, write_current_ability};
use crate::squad::human_team_objects;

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

impl Default for AbilityAges {
    fn default() -> Self {
        Self {
            growth_age: 23,
            ninety_age: 21,
            eighty_age: 19,
            seventy_age: 17,
        }
    }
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

    fn validate(self) -> Result<Self, String> {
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

/// 把人类经理执教的所有 23 岁及以下球员的 CA 增加 `delta`，按年龄限制不超过 PA 的固定比例。
///
/// `ages` 可以调整各年龄上限，百分比固定。`session` 必须以读写方式打开，见
/// [`connect_writable`](crate::connect_writable)。返回实际改动的球员数。
pub fn boost_human_team_abilities(
    session: &Session,
    delta: i16,
    ages: AbilityAges,
) -> Result<usize, String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    let ages = ages.validate()?;
    let today = session
        .game_date()
        .ok_or("the in-game date was not found")?;

    let mut changed = 0;
    for object in human_team_objects(session)? {
        let player = read_player(session, object)?;
        let age = age_in_tenths(player.date_of_birth, today).ok_or_else(|| {
            format!(
                "player {}: the date of birth is after the in-game date",
                player.uid
            )
        })?;
        let Some(ceiling) = ages.ceiling(age, player.potential_ability) else {
            continue;
        };
        let before = i32::from(player.current_ability);
        let after = if delta >= 0 {
            (before + i32::from(delta))
                .min(i32::from(ceiling))
                .max(before)
        } else {
            (before + i32::from(delta)).max(0)
        } as u16;
        if after != player.current_ability {
            write_current_ability(session, object, after)?;
            changed += 1;
        }
    }
    Ok(changed)
}

/// 从出生日期到 `today` 的年龄，单位是十分之一年，四舍五入到一位小数。
///
/// 生日在 `today` 之前时，用当天到生日那天的天数除以这一年的天数；生日还没到时，从上一年生日算起。
fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> Option<u32> {
    let years = u32::from(date_of_birth.age_on(today)?);
    let birthday_passed = (today.month, today.day) >= (date_of_birth.month, date_of_birth.day);
    let (elapsed_days, year_days) = if birthday_passed {
        let birthday = FmDate {
            year: today.year,
            month: date_of_birth.month,
            day: date_of_birth.day,
        };
        (
            u32::from(today.day_of_year()) - u32::from(birthday.day_of_year()),
            days_in_year(today.year),
        )
    } else {
        let last_year = today.year - 1;
        let birthday = FmDate {
            year: last_year,
            month: date_of_birth.month,
            day: date_of_birth.day,
        };
        (
            days_in_year(last_year) - u32::from(birthday.day_of_year())
                + u32::from(today.day_of_year()),
            days_in_year(last_year),
        )
    };
    Some(years * 10 + (elapsed_days * 10 + year_days / 2) / year_days)
}

/// 一年的天数，闰年 366。
fn days_in_year(year: u16) -> u32 {
    u32::from(
        FmDate {
            year,
            month: 12,
            day: 31,
        }
        .day_of_year(),
    )
}

#[cfg(test)]
mod tests {
    use super::{AbilityAges, age_in_tenths};
    use fmlibre_core::FmDate;

    fn date(year: u16, month: u8, day: u8) -> FmDate {
        FmDate { year, month, day }
    }

    #[test]
    fn counts_fractional_years_to_one_decimal() {
        let today = date(2026, 7, 13);
        assert_eq!(age_in_tenths(date(2003, 7, 13), today), Some(230));
        assert_eq!(age_in_tenths(date(2003, 1, 13), today), Some(235));
        assert_eq!(age_in_tenths(date(2003, 7, 14), today), Some(230));
    }

    #[test]
    fn rounds_to_the_nearest_tenth() {
        let today = date(2026, 1, 2);
        // 一天是 1/365 年，约 0.003 年，四舍五入后仍是 .0。
        assert_eq!(age_in_tenths(date(2000, 1, 1), today), Some(260));
        // 18 天约 0.049 年仍是 .0；19 天约 0.052 年进位到 .1。
        assert_eq!(
            age_in_tenths(date(2000, 1, 1), date(2026, 1, 19)),
            Some(260)
        );
        assert_eq!(
            age_in_tenths(date(2000, 1, 1), date(2026, 1, 20)),
            Some(261)
        );
    }

    #[test]
    fn uses_age_tiers_on_the_decimal_age() {
        let ages = AbilityAges::default();
        assert_eq!(ages.ceiling(170, 100), Some(70));
        assert_eq!(ages.ceiling(171, 100), Some(80));
        assert_eq!(ages.ceiling(190, 100), Some(80));
        assert_eq!(ages.ceiling(191, 100), Some(90));
        assert_eq!(ages.ceiling(210, 100), Some(90));
        assert_eq!(ages.ceiling(211, 100), Some(100));
        assert_eq!(ages.ceiling(230, 100), Some(100));
        assert_eq!(ages.ceiling(231, 100), None);
    }
}
