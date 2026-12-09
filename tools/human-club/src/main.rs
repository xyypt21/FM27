//! 读取 FM27 中人类经理执教的所有俱乐部 UID，包括青年队和二队。
//!
//! 只做定向读取：从上游给出的训练经理静态位置出发，读训练经理的 keeper 列表、
//! 每个 keeper 指向的俱乐部对象，再沿俱乐部的关联球队补上青年队、二队等俱乐部。
//! 不扫描俱乐部总表、球员总表或插件内存，也不写任何内存。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{Team, connect, human_teams};

fn main() -> ExitCode {
    match run() {
        Ok(teams) => {
            println!("uid\tname");
            for team in teams {
                println!("{}\t{}", team.uid, team.name);
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<Vec<Team>, String> {
    human_teams(&connect()?)
}
