//! 监视循环：读取游戏日期，按月份推进增 CA，检测读档。

use std::thread::sleep;
use std::time::Duration;

use fm27_read::{boost_human_team_abilities, connect, connect_writable};

use crate::config::Config;

/// 轮询间隔写死为 10 秒。
pub(crate) const POLL_INTERVAL: Duration = Duration::from_secs(10);

/// 一次观察到的游戏状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Observation {
    pub(crate) year: u16,
    pub(crate) month: u8,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub(crate) loads: Option<u64>,
}

impl Observation {
    pub(crate) fn label(self) -> String {
        format!("{:04}-{:02}", self.year, self.month)
    }

    /// 距离 `previous` 过去了几个月；负数表示日期倒退。
    fn months_since(self, previous: Self) -> i32 {
        (i32::from(self.year) - i32::from(previous.year)) * 12 + i32::from(self.month)
            - i32::from(previous.month)
    }

    /// 存档计数变化说明游戏读了存档或重启；任一次读不到计数时无法判断。
    fn load_changed(self, previous: Self) -> bool {
        matches!((previous.loads, self.loads), (Some(before), Some(now)) if before != now)
    }
}

/// 只读打开游戏，读取当前日期和存档计数。
fn observe() -> Result<Observation, String> {
    let session = connect()?;
    let date = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    Ok(Observation {
        year: date.year,
        month: date.month,
        loads: session.loads(),
    })
}

pub(crate) fn watch(config: Config) -> Result<(), String> {
    let mut baseline = None;

    loop {
        match observe() {
            Ok(now) => {
                baseline = match baseline {
                    Some(previous) => advance(previous, now, &config)?,
                    None => {
                        println!("watching from {}", now.label());
                        Some(now)
                    }
                };
            }
            Err(error) => eprintln!("{error}"),
        }
        sleep(POLL_INTERVAL);
    }
}

/// 比较上一轮和当前状态，执行一次月份检查，返回下一轮的基线。
///
/// 加 CA 失败时直接向上返回，由 `watch` 退出，避免下一轮重试时把已经加过的球员再加一次。
fn advance(
    previous: Observation,
    now: Observation,
    config: &Config,
) -> Result<Option<Observation>, String> {
    if now.load_changed(previous) {
        println!("save loaded; baseline reset to {}", now.label());
        return Ok(Some(now));
    }

    match now.months_since(previous) {
        0 => Ok(Some(now)),
        1 => match boost(now, config)? {
            Some(changed) => {
                println!(
                    "{}: month advanced; added up to {} CA to {changed} players",
                    now.label(),
                    config.delta
                );
                Ok(Some(now))
            }
            None => {
                println!(
                    "{}: the game changed before boosting; baseline reset",
                    now.label()
                );
                Ok(None)
            }
        },
        months if months > 1 => Err(format!(
            "month jumped from {} to {}; expected one month at a time",
            previous.label(),
            now.label()
        )),
        _ => Err(format!(
            "date moved back from {} to {}",
            previous.label(),
            now.label()
        )),
    }
}

/// 打开读写会话，确认状态仍是 `expected` 后再加 CA；状态变了返回 `None`。
fn boost(expected: Observation, config: &Config) -> Result<Option<usize>, String> {
    let session = connect_writable()?;
    let date = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    let now = Observation {
        year: date.year,
        month: date.month,
        loads: session.loads(),
    };
    if now != expected {
        return Ok(None);
    }
    boost_human_team_abilities(&session, config.delta, config.ages).map(Some)
}

#[cfg(test)]
mod tests;
