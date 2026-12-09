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
    parse_args(&args)
}

fn parse_args(args: &[String]) -> Result<Config, String> {
    let values = match args.len() {
        0 => [1, 24, 22, 20, 18],
        5 => {
            let mut values = [0u16; 5];

            for (value, arg) in values.iter_mut().zip(args) {
                *value = arg
                    .parse()
                    .map_err(|_| format!("{arg}: expected a non-negative integer"))?;
            }

            values
        }
        _ => return Err(usage()),
    };

    let [delta, growth_age, ninety_age, eighty_age, seventy_age] = values;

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
        },
    })
}

pub(crate) fn usage() -> String {
    "usage: fm27-month-ca [delta growth_age ninety_age eighty_age seventy_age]\n\
     defaults: delta 1, ages 24 22 20 18; the game is checked every 10 seconds"
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::parse_args;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn defaults_to_one_point_and_24_22_20_18() {
        let config = parse_args(&[]).unwrap();
        assert_eq!(config.delta, 1);
        assert_eq!(config.ages.growth_age, 24);
        assert_eq!(config.ages.ninety_age, 22);
        assert_eq!(config.ages.eighty_age, 20);
        assert_eq!(config.ages.seventy_age, 18);
    }

    #[test]
    fn reads_delta_and_four_ages() {
        let config = parse_args(&args(&["2", "23", "21", "19", "17"])).unwrap();
        assert_eq!(config.delta, 2);
        assert_eq!(config.ages.growth_age, 23);
        assert_eq!(config.ages.ninety_age, 21);
        assert_eq!(config.ages.eighty_age, 19);
        assert_eq!(config.ages.seventy_age, 17);
    }

    #[test]
    fn rejects_a_zero_or_missing_delta() {
        assert!(parse_args(&args(&["0", "23", "21", "19", "17"])).is_err());
        assert!(parse_args(&args(&["1", "23", "21", "19"])).is_err());
    }

    #[test]
    fn rejects_arguments_that_are_not_numbers() {
        assert!(parse_args(&args(&["x", "23", "21", "19", "17"])).is_err());
    }
}
