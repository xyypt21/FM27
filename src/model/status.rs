//! 游戏日期和 [`Status`]。

/// 游戏内日期，只在 [`Status`] 内部使用。
///
/// 字段和上游 `FmDate` 一样：年份 `u16`，月和日 `u8`。月份比较在
/// [`crate::monitor`] 里转成 `i32` 再相减，日期倒退时不会无符号下溢。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Date {
    /// 年份。
    pub(crate) year: u16,
    /// 月份，`1..=12`。
    pub(crate) month: u8,
    /// 日，`1..=31`。
    pub(crate) day: u8,
}

impl Date {
    /// 用年月日创建日期，并检查它是否是真实存在的一天。
    ///
    /// 年份必须大于 1900；月份 `1..=12`；日不能超过当月的天数，闰年 2 月允许 29 日。
    /// 规则和上游 `FmDate::from_raw` 一致，非法日期返回 `None`。
    pub(crate) fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let length = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if is_leap(year) => 29,
            2 => 28,
            _ => return None,
        };
        (year > 1900 && (1..=length).contains(&day)).then_some(Self { year, month, day })
    }
}

/// 闰年规则：能被 4 整除但不能被 100 整除，或能被 400 整除。
fn is_leap(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

impl std::fmt::Display for Date {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

/// 游戏的当前状态，同时用于页面显示和月份比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// 游戏内日期；没有日期时为 `None`。
    date: Option<Date>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    loads: Option<i64>,
}

impl Status {
    /// 用完整日期和存档计数创建状态；日期不合法时返回 `None`。
    pub fn loaded(year: u16, month: u8, day: u8, loads: Option<i64>) -> Option<Self> {
        let date = Date::new(year, month, day)?;
        Some(Self {
            date: Some(date),
            loads,
        })
    }

    /// 创建没有日期的状态。
    pub fn unloaded(loads: Option<i64>) -> Self {
        Self { date: None, loads }
    }

    /// 返回 `YYYY-MM-DD`；没有日期时返回 `None`。
    pub fn date_text(&self) -> Option<String> {
        self.date.map(|date| date.to_string())
    }

    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub fn loads(&self) -> Option<i64> {
        self.loads
    }

    /// 内部使用的日期；没有日期时为 `None`。
    pub(crate) fn date(&self) -> Option<Date> {
        self.date
    }

    /// 是否读到了日期。
    pub(crate) fn has_date(&self) -> bool {
        self.date.is_some()
    }
}
