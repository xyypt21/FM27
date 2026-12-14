//! 游戏状态，日期直接使用上游的 [`FmDate`]。

use fmlibre_core::FmDate;

/// 游戏的当前状态，同时用于页面显示和月份比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// 游戏内日期；没有日期时为 `None`。
    pub date: Option<FmDate>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub loads: Option<i64>,
}

impl Status {
    /// 返回 `YYYY-MM-DD`；没有日期时返回 `None`。
    pub fn date_text(&self) -> Option<String> {
        self.date.map(format_date)
    }
}

/// 把日期格式化成 `YYYY-MM-DD`。
pub(crate) fn format_date(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}
