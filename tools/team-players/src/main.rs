//! 列出 FM27 中人类经理执教球队的所有球员：名字、UID、年龄、CA、PA。
//!
//! 只做定向读取：训练经理 → 人类俱乐部 → 俱乐部的第一支球队 → 球队名单里的球员对象。
//! 不扫描俱乐部总表或球员总表，也不写任何内存。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{connect, human_team_players};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let session = connect()?;
    let players = human_team_players(&session)?;
    println!("name\tuid\tage\tca\tpa");
    for player in players {
        let age = player.age.map(|age| age.to_string()).unwrap_or_default();
        println!(
            "{}\t{}\t{}\t{}\t{}",
            player.name, player.uid, age, player.current_ability, player.potential_ability
        );
    }
    Ok(())
}
