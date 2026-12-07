//! 读取 FM27 中人类经理执教的俱乐部 UID。
//!
//! 只做定向读取：从上游给出的训练经理静态位置出发，读训练经理的经理列表、
//! 列表里每个 keeper 指向的俱乐部对象，再读俱乐部对象开头的 UID。
//! 不扫描俱乐部总表、球员总表或插件内存，也不写任何内存。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{Club, connect, human_clubs};

fn main() -> ExitCode {
    match run() {
        Ok(clubs) => {
            for club in clubs {
                println!("{}", club.uid);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<Vec<Club>, String> {
    human_clubs(&connect()?)
}
