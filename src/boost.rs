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
        if player.date_of_birth > today {
            return Err(format!(
                "player {}: the date of birth is after the in-game date",
                player.uid
            ));
        }
        let age = age_in_tenths(player.date_of_birth, today);
        if !(100..=1000).contains(&age) {
            return Err(format!(
                "player {}: age {}.{} is outside 10.0..=100.0",
                player.uid,
                age / 10,
                age % 10
            ));
        }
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

/// 从出生日期到 `today` 的年龄，单位是十分之一年，截断到一位小数（不四舍五入）。
///
/// 用“今年生日”和“今天”在当年日历里的第几天求差；生日还没到时补一整年。
/// 调用方需先确认 `today` 不早于出生日期。
fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> u32 {
    let birthday_passed = (today.month, today.day) >= (date_of_birth.month, date_of_birth.day);
    let years = u32::from(today.year - date_of_birth.year - u16::from(!birthday_passed));
    let birthday = FmDate {
        year: today.year,
        month: date_of_birth.month,
        day: date_of_birth.day,
    };
    let year_days = i32::from(
        FmDate {
            year: today.year,
            month: 12,
            day: 31,
        }
        .day_of_year(),
    );
    let days = i32::from(today.day_of_year()) - i32::from(birthday.day_of_year());
    let elapsed = if days < 0 { days + year_days } else { days };
    years * 10 + elapsed as u32 * 10 / year_days as u32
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
        assert_eq!(age_in_tenths(date(2003, 7, 13), today), 230);
        assert_eq!(age_in_tenths(date(2003, 1, 13), today), 234);
        // 差一天满 23 岁：364/365 截断后是 .9，不是 .0。
        assert_eq!(age_in_tenths(date(2003, 7, 14), today), 229);
    }

    #[test]
    fn truncates_to_one_decimal() {
        let today = date(2026, 1, 2);
        // 一天是 1/365 年，约 0.003 年，保留一位后仍是 .0。
        assert_eq!(age_in_tenths(date(2000, 1, 1), today), 260);
        // 36 天约 0.098 年，仍是 .0。
        assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 6)), 260);
        // 37 天约 0.101 年，截断后是 .1。
        assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 7)), 261);
    }

    #[test]
    fn uses_the_leap_year_length() {
        // 闰年年末：365/366 年，截断后是 .9。
        assert_eq!(age_in_tenths(date(2000, 1, 1), date(2028, 12, 31)), 289);
    }

    #[test]
    fn uses_age_tiers_on_the_decimal_age() {
        let ages = AbilityAges {
            growth_age: 23,
            ninety_age: 21,
            eighty_age: 19,
            seventy_age: 17,
        };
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
