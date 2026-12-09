//! 单次预览：读取当前名单，算出哪些球员会加 CA、加到多少，打印表格，不写入。

use fm27_read::{connect, plan_human_team_abilities};

use crate::config::Config;

pub(crate) fn preview(config: &Config) -> Result<(), String> {
    let session = connect()?;
    let changes = plan_human_team_abilities(&session, config.delta, config.ages)?;

    println!("uid\tname\tage\tca\tnew_ca\tpa");
    for change in &changes {
        let age = format!("{}.{}", change.age / 10, change.age % 10);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            change.uid,
            change.name,
            age,
            change.current_ability,
            change.new_ca,
            change.potential_ability
        );
    }
    println!("{} players would be changed", changes.len());
    Ok(())
}
