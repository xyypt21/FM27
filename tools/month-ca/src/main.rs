//! 持续监视 FM27 的游戏日期，每次月份推进时给人类球队的年轻球员增加 CA。
//!
//! 同时检测读档：存档计数变化时只重置月份基线，不补加 CA。
//! 只沿游戏自己的指针读取，不扫描俱乐部总表或球员总表。

#![cfg(windows)]

use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use fm27_read::{AbilityAges, boost_human_team_abilities, connect, connect_writable};

/// 轮询间隔写死为 10 秒。
const POLL_INTERVAL: Duration = Duration::from_secs(10);

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        println!("{}", usage());
        return ExitCode::SUCCESS;
    }
    match config().and_then(watch) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// 一次观察到的游戏状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Observation {
    month: Month,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    loads: Option<u64>,
}

/// 从游戏日期得到的月份，年份和月份连续编号，便于直接比较和求差。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Month(i64);

impl Month {
    fn of(year: u16, month: u8) -> Self {
        Self(i64::from(year) * 12 + i64::from(month) - 1)
    }

    fn label(self) -> String {
        format!("{:04}-{:02}", self.0 / 12, self.0 % 12 + 1)
    }
}

/// 两次观察之间应该做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// 游戏读了一个存档，按读档处理。
    SaveLoaded,
    /// 月份没变。
    SameMonth,
    /// 月份向前推进了一个月。
    Boost,
}

fn watch(config: Config) -> Result<(), String> {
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
                    Ok(Step::SameMonth) => {
                        baseline = Some(now);
                    }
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
fn boost(months: u16, ages: AbilityAges) -> Result<usize, String> {
    let session = connect_writable()?;
    boost_human_team_abilities(&session, months, ages)
}

/// 比较两次观察；日期倒退或一次前进超过一个月都返回错误。
fn step(previous: &Observation, current: &Observation) -> Result<Step, String> {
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

struct Config {
    /// 每个月的 CA 增量。
    delta: u16,
    ages: AbilityAges,
}

fn config() -> Result<Config, String> {
    let mut delta = 1;
    let mut ages = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--delta=") {
            delta = parse_delta(value)?;
        } else if arg == "--delta" {
            let value = args.next().ok_or("--delta needs a positive integer")?;
            delta = parse_delta(&value)?;
        } else {
            ages.push(arg);
        }
    }

    Ok(Config {
        delta,
        ages: ability_ages(&ages)?,
    })
}

fn parse_delta(value: &str) -> Result<u16, String> {
    match value.parse::<u16>() {
        Ok(0) => Err("delta must be greater than 0".to_owned()),
        Ok(delta) => Ok(delta),
        Err(_) => Err(format!("{value}: delta must be a positive integer")),
    }
}

fn ability_ages(args: &[String]) -> Result<AbilityAges, String> {
    if args.is_empty() {
        return Ok(AbilityAges {
            growth_age: 23,
            ninety_age: 21,
            eighty_age: 19,
            seventy_age: 17,
        });
    }
    if args.len() != 4 {
        return Err(usage());
    }
    let mut values = [0u16; 4];
    for (value, arg) in values.iter_mut().zip(args) {
        *value = arg
            .parse()
            .map_err(|_| format!("{arg}: age must be a non-negative integer"))?;
    }
    Ok(AbilityAges {
        growth_age: values[0],
        ninety_age: values[1],
        eighty_age: values[2],
        seventy_age: values[3],
    })
}

fn usage() -> String {
    "usage: fm27-month-ca [--delta ca_per_month] [growth_age ninety_age eighty_age seventy_age]\n\
     defaults: delta 1, ages 23 21 19 17; the game is checked every 10 seconds"
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Month, Observation, Step, parse_delta, step};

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
