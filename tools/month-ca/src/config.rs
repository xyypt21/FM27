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
    let mut delta: Option<u16> = None;
    let mut growth_age: Option<u16> = None;
    let mut ninety_age: Option<u16> = None;
    let mut eighty_age: Option<u16> = None;
    let mut seventy_age: Option<u16> = None;

    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        match arg.as_str() {
            "--preview" => {
                preview = true;
            }
            "--delta" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("{arg}: missing value"))?;
                delta = Some(parse_u16(value, arg)?);
            }
            "--growth-age" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("{arg}: missing value"))?;
                growth_age = Some(parse_u16(value, arg)?);
            }
            "--ninety-age" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("{arg}: missing value"))?;
                ninety_age = Some(parse_u16(value, arg)?);
            }
            "--eighty-age" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("{arg}: missing value"))?;
                eighty_age = Some(parse_u16(value, arg)?);
            }
            "--seventy-age" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("{arg}: missing value"))?;
                seventy_age = Some(parse_u16(value, arg)?);
            }
            arg if arg.starts_with("--delta=") => {
                delta = Some(parse_u16(&arg["--delta=".len()..], arg)?);
            }
            arg if arg.starts_with("--growth-age=") => {
                growth_age = Some(parse_u16(&arg["--growth-age=".len()..], arg)?);
            }
            arg if arg.starts_with("--ninety-age=") => {
                ninety_age = Some(parse_u16(&arg["--ninety-age=".len()..], arg)?);
            }
            arg if arg.starts_with("--eighty-age=") => {
                eighty_age = Some(parse_u16(&arg["--eighty-age=".len()..], arg)?);
            }
            arg if arg.starts_with("--seventy-age=") => {
                seventy_age = Some(parse_u16(&arg["--seventy-age=".len()..], arg)?);
            }
            _ => return Err(format!("unknown argument: {arg}\n{}", usage())),
        }
        index += 1;
    }

    let delta = delta.unwrap_or(1);
    let growth_age = growth_age.unwrap_or(24);
    let ninety_age = ninety_age.unwrap_or(22);
    let eighty_age = eighty_age.unwrap_or(20);
    let seventy_age = seventy_age.unwrap_or(18);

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

fn parse_u16(text: &str, name: &str) -> Result<u16, String> {
    text.parse::<u16>()
        .map_err(|_| format!("{name}: {text}: expected an integer"))
}

pub(crate) fn usage() -> String {
    "usage: fm27-month-ca [--preview] [--delta=N] [--growth-age=N] [--ninety-age=N] [--eighty-age=N] [--seventy-age=N]\n\
     --preview: only print which players would be changed and by how much, do not write;\n\
     can be placed before or after the other arguments\n\
     defaults: delta 1, ages 24 22 20 18; delta is 1..=200, ages are 1..=100; the game is checked every 10 seconds"
        .to_owned()
}
