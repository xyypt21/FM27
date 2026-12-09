//! 把 FM27 中人类经理执教的所有 23 岁及以下球员的 CA 加一，按年龄限制不超过 PA 的固定比例。
//!
//! 默认年龄上限是 23/21/19/17，分别对应 100%/90%/80%/70% 的 PA；可以在命令行改这四个年龄。
//! 只沿游戏自己的指针定位球员对象，不扫描俱乐部总表或球员总表。

#![cfg(windows)]

use std::process::ExitCode;

use fm27_read::{
    AbilityAges, boost_human_team_abilities, connect_writable, human_team_players, validate_boost,
};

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
    let ages = ability_ages()?;
    let session = connect_writable()?;
    let changed = boost_human_team_abilities(&session, 1, ages)?;
    eprintln!("updated {changed} players");

    println!("name\tuid\tage\tca\tpa");
    for player in human_team_players(&session)? {
        let age = format!("{}.{}", player.age / 10, player.age % 10);
        println!(
            "{}\t{}\t{}\t{}\t{}",
            player.name, player.uid, age, player.current_ability, player.potential_ability
        );
    }
    Ok(())
}

fn ability_ages() -> Result<AbilityAges, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        return validate_boost(
            1,
            AbilityAges {
                growth_age: 23,
                ninety_age: 21,
                eighty_age: 19,
                seventy_age: 17,
            },
        );
    }
    if args.len() != 4 {
        return Err(usage());
    }
    let mut values = [0u16; 4];
    for (value, arg) in values.iter_mut().zip(&args) {
        *value = arg
            .parse()
            .map_err(|_| format!("{arg}: age must be an integer"))?;
    }
    validate_boost(
        1,
        AbilityAges {
            growth_age: values[0],
            ninety_age: values[1],
            eighty_age: values[2],
            seventy_age: values[3],
        },
    )
}

fn usage() -> String {
    "usage: fm27-team-ca [growth_age ninety_age eighty_age seventy_age]\n\
     ages must be given from the largest tier to the smallest"
        .to_owned()
}
