//! 命令行参数解析：每月 CA 增量、四个年龄档位，以及是否只预览不写入。

use fm27_read::{AbilityAges, validate_boost};

/// 从命令行解析出的配置。
pub(crate) struct Config {
    /// 每个月的 CA 增量，必须在 `1..=200`。
    pub(crate) delta: u16,
    pub(crate) ages: AbilityAges,
    /// 只算出会改哪些球员、改到多少，打印后退出，不写入游戏内存。
    pub(crate) preview: bool,
}

pub(crate) fn config() -> Result<Config, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let mut preview = false;
    let mut rest = Vec::new();
    for arg in args {
        if arg == "--preview" {
            preview = true;
        } else {
            rest.push(arg);
        }
    }

    let (delta, [growth_age, ninety_age, eighty_age, seventy_age]) = match rest.len() {
        0 => (1u16, [24u16, 22, 20, 18]),
        5 => {
            let delta = rest[0]
                .parse()
                .map_err(|_| format!("{}: expected an integer from 1 to 200", rest[0]))?;
            let mut ages = [0u16; 4];

            for (value, arg) in ages.iter_mut().zip(&rest[1..]) {
                *value = arg
                    .parse()
                    .map_err(|_| format!("{arg}: expected an integer from 1 to 100"))?;
            }

            (delta, ages)
        }
        _ => return Err(usage()),
    };

    let ages = validate_boost(
        delta,
        AbilityAges {
            growth_age,
            ninety_age,
            eighty_age,
            seventy_age,
        },
    )?;

    Ok(Config {
        delta,
        ages,
        preview,
    })
}

pub(crate) fn usage() -> String {
    "usage: fm27-month-ca [--preview] [delta growth_age ninety_age eighty_age seventy_age]\n\
     --preview: only print which players would be changed and by how much, do not write;\n\
     can be placed before or after the other arguments\n\
     defaults: delta 1, ages 24 22 20 18; delta is 1..=200, ages are 1..=100; the game is checked every 10 seconds"
        .to_owned()
}
