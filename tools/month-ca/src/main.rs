//! 持续监视 FM27 的游戏日期，每次月份推进时给人类球队的年轻球员增加 CA。
//!
//! 同时检测读档：存档计数变化时只重置月份基线，不补加 CA。
//! 只沿游戏自己的指针读取，不扫描俱乐部总表或球员总表。

#![cfg(windows)]

mod config;
mod watch;

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        println!("{}", config::usage());
        return ExitCode::SUCCESS;
    }
    match config::config().and_then(watch::watch) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}
