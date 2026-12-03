//! 根据出生日期和游戏内日期计算年龄（年 + 十分之一年）。

use chrono::{Months, NaiveDate};

/// 游戏保存的日历日期：年、月、日。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ymd {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

impl Ymd {
    pub fn new(year: u16, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }
}

/// 返回年龄（年 + 十分之一年）：已满的年数，加上上个生日以来的天数除以 365.25，再截断到十分位。
/// 出生日期晚于游戏日期，或游戏无法表示该出生日期时返回 `None`。
pub fn age_tenths_on(birth: Ymd, today: Ymd) -> Option<f32> {
    if !(1901..2100).contains(&birth.year) {
        return None;
    }
    let birth = naive(birth)?;
    let today = naive(today)?;
    // 出生日期在未来时 `years_since` 返回 `None`。
    let whole = today.years_since(birth)?;
    // 2 月 29 日出生的人，在平年按 2 月 28 日过生日；`Months` 会把日期限制在当月最后一天。
    let last_birthday = birth.checked_add_months(Months::new(whole * 12))?;
    let since = (today - last_birthday).num_days();
    let tenths = (f64::from(whole) + since as f64 / 365.25) * 10.0;
    Some((tenths as i32) as f32 / 10.0)
}

fn naive(date: Ymd) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(i32::from(date.year), u32::from(date.month), u32::from(date.day))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn age_carries_tenths_and_handles_leap_days() {
        let today = Ymd::new(2026, 7, 18);
        let age = |birth: Ymd| age_tenths_on(birth, today);
        assert!((age(Ymd::new(2000, 7, 21)).unwrap() - 25.9).abs() < 0.05); // 离 26 岁还差三天
        assert!((age(Ymd::new(2000, 7, 18)).unwrap() - 26.0).abs() < 0.05);
        assert_eq!(age(Ymd::new(2027, 1, 1)), None);

        // 2 月 29 日出生的人，在平年按 2 月 28 日过生日。
        let leap = Ymd::new(2000, 2, 29);
        let age = age_tenths_on(leap, Ymd::new(2025, 2, 28)).unwrap();
        assert!((age - 24.9).abs() < 0.05, "{age}");
        let age = age_tenths_on(leap, Ymd::new(2025, 3, 1)).unwrap();
        assert!((age - 25.0).abs() < 0.05, "{age}");

        // 日历上不存在的日期。
        assert_eq!(age_tenths_on(Ymd::new(2025, 2, 30), today), None);
    }
}
