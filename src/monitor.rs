//! 月份监视：比较前后两次状态，决定是否进入下一轮增长。
//!
//! 这里只做比较，不读游戏、不写 CA，也不负责轮询间隔。

use std::fmt;

use crate::model::Status;

/// 日期倒退或一次跨过多个月。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonthError {
    /// 任一次状态没有读档。
    NotLoaded,
    /// 月份差大于 1。
    Jump {
        /// 上一次的日期。
        previous: String,
        /// 这一次的日期。
        current: String,
    },
    /// 日期倒退。
    Back {
        /// 上一次的日期。
        previous: String,
        /// 这一次的日期。
        current: String,
    },
}

impl fmt::Display for MonthError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLoaded => formatter.write_str("the game is not loaded"),
            Self::Jump { previous, current } => write!(
                formatter,
                "month jumped from {previous} to {current}; expected one month at a time"
            ),
            Self::Back { previous, current } => {
                write!(formatter, "date moved back from {previous} to {current}")
            }
        }
    }
}

impl std::error::Error for MonthError {}

/// 判断游戏是否已经读档。
///
/// 日期和存档计数都可用时才算已读档。
pub fn is_loaded(status: &Status) -> bool {
    status.has_date() && status.loads().is_some()
}

/// 返回月份前进的步数。
///
/// # Returns
///
/// `0` 表示月份没变，`1` 表示正好前进一个月。
///
/// # Errors
///
/// 任一次状态没有读档时返回 [`MonthError::NotLoaded`]；月份差大于 1 返回
/// [`MonthError::Jump`]，小于 0 返回 [`MonthError::Back`]。
pub fn month_step(previous: &Status, current: &Status) -> Result<i32, MonthError> {
    if !(is_loaded(previous) && is_loaded(current)) {
        return Err(MonthError::NotLoaded);
    }
    let previous_date = previous.date().expect("loaded status has a date");
    let current_date = current.date().expect("loaded status has a date");
    let gap = (i32::from(current_date.year) - i32::from(previous_date.year)) * 12
        + i32::from(current_date.month)
        - i32::from(previous_date.month);
    match gap {
        0 | 1 => Ok(gap),
        gap if gap > 1 => Err(MonthError::Jump {
            previous: crate::model::format_date(previous_date),
            current: crate::model::format_date(current_date),
        }),
        _ => Err(MonthError::Back {
            previous: crate::model::format_date(previous_date),
            current: crate::model::format_date(current_date),
        }),
    }
}

/// 判断两轮状态之间是否读过存档。
///
/// 两次状态都已读档且 `loads` 不相等时返回 `true`；任一次没有读档时无法判断，
/// 返回 `false`。
pub fn load_changed(previous: &Status, current: &Status) -> bool {
    is_loaded(previous) && is_loaded(current) && previous.loads() != current.loads()
}
