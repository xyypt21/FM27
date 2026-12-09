//! 命令行参数解析：每月 CA 增量和四个年龄档位。

use fm27_read::AbilityAges;

/// 从命令行解析出的配置。
pub(crate) struct Config {
    /// 每个月的 CA 增量，必须大于 0。
    pub(crate) delta: u16,
    pub(crate) ages: AbilityAges,
}

pub(crate) fn config() -> Result<Config, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let (delta, [growth_age, ninety_age, eighty_age, seventy_age]) = match args.len() {
        0 => (1u16, [24u8, 22, 20, 18]),
        5 => {
            let delta = args[0]
                .parse()
                .map_err(|_| format!("{}: expected a non-negative integer", args[0]))?;
            let mut ages = [0u8; 4];

            for (value, arg) in ages.iter_mut().zip(&args[1..]) {
                *value = arg
                    .parse()
                    .map_err(|_| format!("{arg}: expected an integer from 1 to 100"))?;
            }

            (delta, ages)
        }
        _ => return Err(usage()),
    };

    if delta == 0 {
        return Err("delta must be greater than 0".to_owned());
    }

    Ok(Config {
        delta,
        ages: AbilityAges {
            growth_age,
            ninety_age,
            eighty_age,
            seventy_age,
        }
        .validate()?,
    })
}

pub(crate) fn usage() -> String {
    "usage: fm27-month-ca [delta growth_age ninety_age eighty_age seventy_age]\n\
     defaults: delta 1, ages 24 22 20 18; ages are 1..=100; the game is checked every 10 seconds"
        .to_owned()
}
