//! 命令行参数解析：每月 CA 增量 `--delta` 和四个年龄档位。

use fm27_read::AbilityAges;

/// 从命令行解析出的配置。
pub(crate) struct Config {
    /// 每个月的 CA 增量，必须大于 0。
    pub(crate) delta: u16,
    pub(crate) ages: AbilityAges,
}

pub(crate) fn config() -> Result<Config, String> {
    let mut delta = 1;
    let mut ages = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if let Some(value) = arg.strip_prefix("--delta=") {
            delta = parse_delta(value)?;
        } else if arg == "--delta" {
            let value = args.next().ok_or("--delta needs a positive integer")?;
            delta = parse_delta(&value)?;
        } else {
            ages.push(arg);
        }
    }

    Ok(Config {
        delta,
        ages: ability_ages(&ages)?,
    })
}

pub(crate) fn parse_delta(value: &str) -> Result<u16, String> {
    match value.parse::<u16>() {
        Ok(0) => Err("delta must be greater than 0".to_owned()),
        Ok(delta) => Ok(delta),
        Err(_) => Err(format!("{value}: delta must be a positive integer")),
    }
}

fn ability_ages(args: &[String]) -> Result<AbilityAges, String> {
    if args.is_empty() {
        return Ok(AbilityAges {
            growth_age: 23,
            ninety_age: 21,
            eighty_age: 19,
            seventy_age: 17,
        });
    }
    if args.len() != 4 {
        return Err(usage());
    }
    let mut values = [0u16; 4];
    for (value, arg) in values.iter_mut().zip(args) {
        *value = arg
            .parse()
            .map_err(|_| format!("{arg}: age must be a non-negative integer"))?;
    }
    Ok(AbilityAges {
        growth_age: values[0],
        ninety_age: values[1],
        eighty_age: values[2],
        seventy_age: values[3],
    })
}

pub(crate) fn usage() -> String {
    "usage: fm27-month-ca [--delta ca_per_month] [growth_age ninety_age eighty_age seventy_age]\n\
     defaults: delta 1, ages 23 21 19 17; the game is checked every 10 seconds"
        .to_owned()
}
