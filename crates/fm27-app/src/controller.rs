//! 月份状态机：比较前后两次状态，决定等待、重读还是写入。
//!
//! 这里只保存基线和等待标记，不读游戏、不写 CA。轮询在 [`crate::watch`]，写入也由它
//! 调用 [`fm27_game::Game`]；规则判断全部来自 [`fm27_core::monitor`]。

use fm27_core::Status;
use fm27_core::monitor::{MonthError, is_loaded, load_changed, month_step};

/// 一轮检查后要执行的动作。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// 没有读档；第一次进入等待时记录日志。
    Wait,
    /// 没有读档；已经记录过等待日志。
    StillWaiting,
    /// 第一次读到已读档的状态，记录基线。
    Start,
    /// 存档计数变了，重置基线。
    Reload,
    /// 月份正好前进一个月，准备写入。
    Grow,
    /// 月份没变，不需要动作。
    Nothing,
    /// 月份比较失败；基线已经清空。
    Reset(MonthError),
}

/// 保存基线状态和等待标记。
///
/// 第一次读到已读档状态时把当轮状态记作基线；之后每轮拿上一轮基线比较。日期跳月或
/// 倒退时清空基线，等到下一轮重新建立。
#[derive(Clone, Debug, Default)]
pub struct Controller {
    baseline: Option<Status>,
    waiting_for_save: bool,
}

impl Controller {
    /// 创建还没有基线的控制器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 检查一轮状态，返回需要执行的动作。
    ///
    /// 顺序和旧的 Python 实现一致：先处理未读档，再建立基线，然后判断是否换档，最后
    /// 判断月份。换档优先于月份，所以读档后的同一个月不会被当成增长。
    pub fn check(&mut self, status: &Status) -> Action {
        if !is_loaded(status) {
            if self.waiting_for_save {
                return Action::StillWaiting;
            }
            self.waiting_for_save = true;
            return Action::Wait;
        }
        self.waiting_for_save = false;

        let Some(previous) = self.baseline.take() else {
            self.baseline = Some(status.clone());
            return Action::Start;
        };
        self.baseline = Some(status.clone());

        if load_changed(&previous, status) {
            return Action::Reload;
        }
        match month_step(&previous, status) {
            Ok(1) => Action::Grow,
            Ok(_) => Action::Nothing,
            Err(error) => {
                self.baseline = None;
                Action::Reset(error)
            }
        }
    }

    /// 返回当前基线；测试和日志使用。
    pub fn baseline(&self) -> Option<&Status> {
        self.baseline.as_ref()
    }
}
