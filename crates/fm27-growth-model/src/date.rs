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
mod tests;
