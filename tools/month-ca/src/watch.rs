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
pub(crate) struct Month(pub(crate) i64);

impl Month {
    pub(crate) fn of(year: u16, month: u8) -> Self {
        Self(i64::from(year) * 12 + i64::from(month) - 1)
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

/// 以读写方式打开游戏，并按月份差增加 CA。
fn boost(delta: u16, ages: AbilityAges) -> Result<usize, String> {
    let session = connect_writable()?;
    boost_human_team_abilities(&session, delta, ages)
}

pub(crate) fn watch(config: Config) -> Result<(), String> {
    let mut baseline: Option<Observation> = None;

    loop {
        match observe() {
            Ok(now) => match baseline {
                None => {
                    println!("watching from {}", now.month.label());
                    baseline = Some(now);
                }
                Some(previous) => match step(&previous, &now) {
                    Ok(Step::SaveLoaded) => {
                        println!("save loaded; baseline reset to {}", now.month.label());
                        baseline = Some(now);
                    }
                    Ok(Step::SameMonth) => {}
                    Ok(Step::Boost) => match boost(config.delta, config.ages) {
                        Ok(changed) => {
                            println!(
                                "{}: month advanced; added up to {} CA to {changed} players",
                                now.month.label(),
                                config.delta
                            );
                            baseline = Some(now);
                        }
                        Err(error) => eprintln!("{}: {error}", now.month.label()),
                    },
                    Err(error) => return Err(error),
                },
            },
            Err(error) => eprintln!("{error}"),
        }
        sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    use super::{Month, Observation, Step, step};
    use crate::config::parse_delta;

    fn observation(year: u16, month: u8, loads: Option<u64>) -> Observation {
        Observation {
            month: Month::of(year, month),
            loads,
        }
    }

    #[test]
    fn labels_the_month() {
        assert_eq!(Month::of(2026, 7).label(), "2026-07");
        assert_eq!(Month::of(2027, 1).label(), "2027-01");
    }

    #[test]
    fn advances_by_one_month() {
        let previous = observation(2026, 7, Some(3));
        let current = observation(2026, 8, Some(3));
        assert_eq!(step(&previous, &current), Ok(Step::Boost));
    }

    #[test]
    fn a_save_load_resets_before_the_month_comparison() {
        let previous = observation(2026, 7, Some(3));
        let current = observation(2026, 9, Some(4));
        assert_eq!(step(&previous, &current), Ok(Step::SaveLoaded));
    }

    #[test]
    fn a_reset_save_counter_also_counts_as_a_load() {
        let previous = observation(2026, 7, Some(7));
        let current = observation(2026, 9, Some(1));
        assert_eq!(step(&previous, &current), Ok(Step::SaveLoaded));
    }

    #[test]
    fn a_month_jump_is_an_error() {
        let previous = observation(2026, 7, Some(3));
        let current = observation(2026, 9, Some(3));
        assert!(step(&previous, &current).is_err());
    }

    #[test]
    fn a_backwards_date_is_an_error() {
        let previous = observation(2026, 9, Some(3));
        let current = observation(2026, 7, Some(3));
        assert!(step(&previous, &current).is_err());
    }

    #[test]
    fn an_unchanged_month_does_nothing() {
        let previous = observation(2026, 7, Some(3));
        let current = observation(2026, 7, Some(3));
        assert_eq!(step(&previous, &current), Ok(Step::SameMonth));
    }

    #[test]
    fn the_delta_must_be_positive() {
        assert_eq!(parse_delta("3"), Ok(3));
        assert!(parse_delta("0").is_err());
        assert!(parse_delta("-1").is_err());
        assert!(parse_delta("abc").is_err());
    }
}
