//! 纯文本格式化：日期和年龄。
//!
//! 这里只把值转成页面、日志和 JSON 共用的字符串，不依赖游戏状态，也不做校验。

use fmlibre_core::FmDate;

/// 把日期格式化成 `YYYY-MM-DD`。
pub fn date_text(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// 把十分之一年的年龄格式化成一位小数，例如 `240` → `"24.0"`。
///
/// 只做整数除法和取模，不四舍五入。
pub fn age_text(age_tenths: u16) -> String {
    format!("{}.{}", age_tenths / 10, age_tenths % 10)
}
