//! 读取 FM27 中人类经理控制的所有球队 UID，包括第一队、青年队和二队。
//!
//! 只做定向读取：从上游给出的训练经理静态位置出发，读训练经理的 keeper 列表、
//! 每个 keeper 指向的俱乐部对象，再沿俱乐部的关联球队补上青年队、二队等俱乐部。
//! 不扫描俱乐部总表、球员总表或插件内存，也不写任何内存。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{Session, connect, managed_teams};

/// 球队 UID。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的偏移；每支球队
/// 都从同一个字段读自己的 UID。`+0x10` 是同一值的副本，`+0x08` 是另一个内部 ID。
const TEAM_UID: u64 = 0x0C;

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
        .map(|team| team_uid(&session, team.address))
        .collect()
}

fn team_uid(session: &Session, address: u64) -> Result<u32, String> {
    let at = address + TEAM_UID;
    session
        .process
        .read_u32(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}
