//! 监视循环：读取游戏日期，按月份推进增 CA，检测读档。

use std::thread::sleep;
use std::time::Duration;

use fm27_read::{AbilityAges, boost_human_team_abilities, connect, connect_writable};

use crate::config::Config;

/// 轮询间隔写死为 10 秒。
pub(crate) const POLL_INTERVAL: Duration = Duration::from_secs(10);

/// 一次观察到的游戏状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Observation {
    pub(crate) month: Month,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub(crate) loads: Option<u64>,
}

/// 从游戏日期得到的月份，年份和月份连续编号，便于直接比较和求差。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Month(pub(crate) i32);

impl Month {
    pub(crate) fn of(year: u16, month: u8) -> Self {
        Self(i32::from(year) * 12 + i32::from(month) - 1)
    }

    pub(crate) fn label(self) -> String {
        format!("{:04}-{:02}", self.0 / 12, self.0 % 12 + 1)
    }
}

/// 两次观察之间应该做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// 游戏读了一个存档，按读档处理。
    SaveLoaded,
    /// 月份没变。
    SameMonth,
    /// 月份向前推进了一个月。
    Boost,
}

/// 比较两次观察；日期倒退或一次前进超过一个月都返回错误。
pub(crate) fn step(previous: &Observation, current: &Observation) -> Result<Step, String> {
    if save_loaded(previous.loads, current.loads) {
        return Ok(Step::SaveLoaded);
    }
    match current.month.0 - previous.month.0 {
        0 => Ok(Step::SameMonth),
        1 => Ok(Step::Boost),
        months if months > 1 => Err(format!(
            "month jumped from {} to {}; expected one month at a time",
            previous.month.label(),
            current.month.label()
        )),
        _ => Err(format!(
            "date moved back from {} to {}",
            previous.month.label(),
            current.month.label()
        )),
    }
}

/// 存档计数变化说明游戏读了存档或重启后计数重新开始；读不到计数时无法判断。
fn save_loaded(previous: Option<u64>, current: Option<u64>) -> bool {
    matches!((previous, current), (Some(before), Some(now)) if now != before)
}

/// 只读打开游戏，读取当前日期和存档计数。
fn observe() -> Result<Observation, String> {
    let session = connect()?;
    let date = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    Ok(Observation {
        month: Month::of(date.year, date.month),
        loads: session.loads(),
    })
}

/// 以读写方式打开游戏，并在确认状态没变后按月份差增加 CA。
///
/// `observe` 和这里打开读写会话之间可能发生了读档；重新读一次日期和存档计数，
/// 和 `expected` 不一致时返回 `None`，由调用方重置基线并跳过这次写入。
fn boost(expected: Observation, delta: u16, ages: AbilityAges) -> Result<Option<usize>, String> {
    let session = connect_writable()?;
    let date = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    let current = Observation {
        month: Month::of(date.year, date.month),
        loads: session.loads(),
    };
    if current != expected {
        return Ok(None);
    }
    boost_human_team_abilities(&session, delta, ages).map(Some)
}

pub(crate) fn watch(config: Config) -> Result<(), String> {
    let mut baseline: Option<Observation> = None;

    loop {
        match observe() {
            Ok(now) => baseline = tick(baseline, now, &config)?,
            Err(error) => eprintln!("{error}"),
        }
        sleep(POLL_INTERVAL);
    }
}

/// 处理一次观察结果，返回下一次比较用的基线。
///
/// 加 CA 失败时直接返回错误并退出，避免下一轮重试时把已经加过的球员再加一次。
fn tick(
    baseline: Option<Observation>,
    now: Observation,
    config: &Config,
) -> Result<Option<Observation>, String> {
    let Some(previous) = baseline else {
        println!("watching from {}", now.month.label());
        return Ok(Some(now));
    };

    match step(&previous, &now)? {
        Step::SameMonth => Ok(Some(now)),
        Step::SaveLoaded => {
            println!("save loaded; baseline reset to {}", now.month.label());
            Ok(Some(now))
        }
        Step::Boost => match boost(now, config.delta, config.ages)? {
            Some(changed) => {
                println!(
                    "{}: month advanced; added up to {} CA to {changed} players",
                    now.month.label(),
                    config.delta
                );
                Ok(Some(now))
            }
            None => {
                println!(
                    "{}: game state changed before boosting; baseline reset",
                    now.month.label()
                );
                Ok(None)
            }
        },
    }
}

#[cfg(test)]
mod tests;
