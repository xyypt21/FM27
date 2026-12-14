//! 游戏状态，日期直接使用上游的 [`FmDate`]。

use fmlibre_core::FmDate;

/// 游戏的当前状态，同时用于页面显示和月份比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// 游戏内日期；没有日期时为 `None`。
    date: Option<FmDate>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    loads: Option<i64>,
}

impl Status {
    /// 用完整日期和存档计数创建状态；日期不合法时返回 `None`。
    ///
    /// 年份必须大于 1900，月和日必须真实存在；校验由 [`FmDate::from_number`] 完成。
    pub fn loaded(year: u16, month: u8, day: u8, loads: Option<i64>) -> Option<Self> {
        let number = i64::from(year) * 10_000 + i64::from(month) * 100 + i64::from(day);
        let date = FmDate::from_number(number).filter(|date| date.year > 1900)?;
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
        self.date.map(format_date)
    }

    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub fn loads(&self) -> Option<i64> {
        self.loads
    }

    /// 内部使用的日期；没有日期时为 `None`。
    pub(crate) fn date(&self) -> Option<FmDate> {
        self.date
    }

    /// 是否读到了日期。
    pub(crate) fn has_date(&self) -> bool {
        self.date.is_some()
    }
}

/// 把日期格式化成 `YYYY-MM-DD`。
pub(crate) fn format_date(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}
