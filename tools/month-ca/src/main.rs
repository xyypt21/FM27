//! 持续监视 FM27 的游戏日期，每次月份推进时给人类球队的年轻球员增加 CA。
//!
//! 同时检测读档和游戏重启：重新读档或换了一个游戏进程时只重置月份基线，不补加 CA。
//! 只沿游戏自己的指针读取，不扫描俱乐部总表或球员总表。

#![cfg(windows)]

use std::process::ExitCode;
use std::thread::sleep;
use std::time::Duration;

use fm27_read::{AbilityAges, boost_human_team_abilities, connect, connect_writable};

/// 默认轮询间隔，单位秒。
const DEFAULT_INTERVAL: u64 = 10;

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        println!("{}", usage());
        return ExitCode::SUCCESS;
    }
    match config().and_then(|config| watch(&config)) {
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
    pid: u32,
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
    /// 换了游戏进程，按重启处理。
    GameRestarted,
    /// 游戏读了一个存档，按读档处理。
    SaveLoaded,
    /// 日期倒退但没检测到读档。
    DateWentBack,
    /// 月份没变。
    SameMonth,
    /// 月份向前推进了这么多。
    Boost { months: i64 },
}

fn watch(config: &Config) -> Result<(), String> {
    let mut baseline: Option<Observation> = None;

    loop {
        match observe() {
            Ok(now) => match baseline {
                None => {
                    println!("watching from {}", now.month.label());
                    baseline = Some(now);
                }
                Some(previous) => match step(&previous, &now) {
                    Step::GameRestarted => {
                        println!("game restarted; baseline reset to {}", now.month.label());
                        baseline = Some(now);
                    }
                    Step::SaveLoaded => {
                        println!("save loaded; baseline reset to {}", now.month.label());
                        baseline = Some(now);
                    }
                    Step::DateWentBack => {
                        println!("date moved back; baseline reset to {}", now.month.label());
                        baseline = Some(now);
                    }
                    Step::SameMonth => {
                        baseline = Some(now);
                    }
                    Step::Boost { months } => match boost(delta(months), config.ages) {
                        Ok(changed) => {
                            println!(
                                "{}: month advanced by {months}; updated {changed} players",
                                now.month.label()
                            );
                            baseline = Some(now);
                        }
                        Err(error) => eprintln!("{}: {error}", now.month.label()),
                    },
                },
            },
            Err(error) => eprintln!("{error}"),
        }
        sleep(config.interval);
    }
}

/// 只读打开游戏，读取当前日期和存档计数。
fn observe() -> Result<Observation, String> {
    let session = connect()?;
    let date = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    Ok(Observation {
        pid: session.process.pid(),
        month: Month::of(date.year, date.month),
        loads: session.loads(),
    })
}

/// 以读写方式打开游戏，并按月份差增加 CA。
fn boost(months: u16, ages: AbilityAges) -> Result<usize, String> {
    let session = connect_writable()?;
    boost_human_team_abilities(&session, months, ages)
}

fn step(previous: &Observation, current: &Observation) -> Step {
    if current.pid != previous.pid {
        return Step::GameRestarted;
    }
    if save_loaded(previous.loads, current.loads) {
        return Step::SaveLoaded;
    }
    if current.month.0 > previous.month.0 {
        Step::Boost {
            months: current.month.0 - previous.month.0,
        }
    } else if current.month.0 < previous.month.0 {
        Step::DateWentBack
    } else {
        Step::SameMonth
    }
}

/// 存档计数变大说明游戏读了一个存档；读不到计数时无法判断。
fn save_loaded(previous: Option<u64>, current: Option<u64>) -> bool {
    matches!((previous, current), (Some(before), Some(now)) if now > before)
}

fn delta(months: i64) -> u16 {
    u16::try_from(months).unwrap_or(u16::MAX)
}

struct Config {
    interval: Duration,
    ages: AbilityAges,
}

fn config() -> Result<Config, String> {
    let mut interval = DEFAULT_INTERVAL;
    let mut ages = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--interval=") {
            interval = parse_interval(value)?;
        } else if arg == "--interval" {
            let value = args.next().ok_or("--interval needs a number of seconds")?;
            interval = parse_interval(&value)?;
        } else {
            ages.push(arg);
        }
    }

    if interval == 0 {
        return Err("interval must be at least 1 second".to_owned());
    }
    Ok(Config {
        interval: Duration::from_secs(interval),
        ages: ability_ages(&ages)?,
    })
}

fn parse_interval(value: &str) -> Result<u64, String> {
    value
        .parse()
        .map_err(|_| format!("{value}: interval must be a non-negative integer"))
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
    "usage: fm27-month-ca [--interval seconds] [growth_age ninety_age eighty_age seventy_age]\n\
     defaults: interval 10 seconds, ages 23 21 19 17"
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Month, Observation, Step, step};

    fn observation(pid: u32, year: u16, month: u8, loads: Option<u64>) -> Observation {
        Observation {
            pid,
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
    fn advances_by_the_number_of_months() {
        let previous = observation(1, 2026, 7, Some(3));
        let current = observation(1, 2026, 9, Some(3));
        assert_eq!(step(&previous, &current), Step::Boost { months: 2 });
    }

    #[test]
    fn a_save_load_resets_before_the_month_comparison() {
        let previous = observation(1, 2026, 7, Some(3));
        let current = observation(1, 2026, 9, Some(4));
        assert_eq!(step(&previous, &current), Step::SaveLoaded);
    }

    #[test]
    fn a_new_process_resets_before_a_save_load() {
        let previous = observation(1, 2026, 7, Some(3));
        let current = observation(2, 2026, 9, Some(4));
        assert_eq!(step(&previous, &current), Step::GameRestarted);
    }

    #[test]
    fn a_backwards_date_resets() {
        let previous = observation(1, 2026, 9, Some(3));
        let current = observation(1, 2026, 7, Some(3));
        assert_eq!(step(&previous, &current), Step::DateWentBack);
    }

    #[test]
    fn an_unchanged_month_does_nothing() {
        let previous = observation(1, 2026, 7, Some(3));
        let current = observation(1, 2026, 7, Some(3));
        assert_eq!(step(&previous, &current), Step::SameMonth);
    }
}
