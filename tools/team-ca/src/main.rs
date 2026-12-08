//! 把 FM27 中人类经理执教的所有球队球员的 CA 加一。
//!
//! 只沿游戏自己的指针定位球员对象，再改写对象的当前能力字段；不扫描俱乐部总表或球员总表。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{boost_human_team_abilities, connect_writable, human_team_players};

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
    let session = connect_writable()?;
    let changed = boost_human_team_abilities(&session, 1)?;
    eprintln!("updated {changed} players");
    println!("name\tuid\tca\tpa");
    for player in human_team_players(&session)? {
        println!(
            "{}\t{}\t{}\t{}",
            player.name, player.uid, player.current_ability, player.potential_ability
        );
    }
    Ok(())
}
