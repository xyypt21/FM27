//! 持续监视 FM27 的游戏日期，每次月份推进时给人类球队的年轻球员增加 CA。
//!
//! 带 `--preview` 时只读一次名单、打印会改哪些球员、加到多少，不写入，然后退出。
//! 不带 `--preview` 时进入持续监视循环，每 10 秒检查一次，月份推进才写入。
//!
//! 同时检测读档：存档计数变化时只重置月份基线，不补加 CA。
//! 只沿游戏自己的指针读取，不扫描俱乐部总表或球员总表。

#![cfg(windows)]

mod config;
mod preview;
mod watch;

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--help" || arg == "-h") {
        println!("{}", config::usage());
        return ExitCode::SUCCESS;
    }
    let config = match config::config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::FAILURE;
        }
    };
    if config.preview {
        match preview::preview(&config) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    } else {
        match watch::watch(config) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    }
}
