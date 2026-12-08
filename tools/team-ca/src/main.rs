//! 按 UID 把 FM27 中人类球队的一名球员的 CA 加一，但不超过 PA。
//!
//! 只沿游戏自己的指针在人类经理的球队名单里找对象，再改写当前能力字段；不扫描俱乐部总表或球员总表。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{boost_player_ability, connect_writable};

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
    let uid = player_uid()?;
    let session = connect_writable()?;
    let player = boost_player_ability(&session, uid, 1)?;
    let born = format!(
        "{:04}-{:02}-{:02}",
        player.date_of_birth.year, player.date_of_birth.month, player.date_of_birth.day
    );
    println!("name\tuid\tborn\tca\tpa");
    println!(
        "{}\t{}\t{}\t{}\t{}",
        player.name, player.uid, born, player.current_ability, player.potential_ability
    );
    Ok(())
}

fn player_uid() -> Result<u32, String> {
    let mut args = std::env::args().skip(1);
    let uid = args
        .next()
        .ok_or("usage: fm27-team-ca <uid>")?
        .parse()
        .map_err(|_| "the UID must be a non-negative integer".to_owned())?;
    if args.next().is_some() {
        return Err("usage: fm27-team-ca <uid>".to_owned());
    }
    Ok(uid)
}
