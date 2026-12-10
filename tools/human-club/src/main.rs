//! 读取 FM27 中人类经理控制的所有球队 UID，包括第一队、青年队和二队。
//!
//! 只做定向读取：从上游给出的训练经理静态位置出发，读训练经理的 keeper 列表、
//! 每个 keeper 指向的俱乐部对象，再沿俱乐部的关联球队补上青年队、二队等俱乐部。
//! 不扫描俱乐部总表、球员总表或插件内存，也不写任何内存。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{connect, managed_teams};

fn main() -> ExitCode {
    match run() {
        Ok(teams) => {
            for uid in teams {
                println!("{uid}");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<Vec<u32>, String> {
    let session = connect()?;
    managed_teams(&session)?
        .iter()
        .map(|team| team.uid(&session))
        .collect()
}
