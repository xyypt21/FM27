//! CA/PA/年龄校验和 CA 写入。
//!
//! 写入用球员读取时记下的地址和人员区块偏移定位字段，新 CA 不能高于 PA，
//! 写完再读回确认。增长规则不在这里，Rust 只执行调用方算好的目标 CA。

use fmlibre_core::{FmDate, Session};

use crate::players::Player;
use crate::session::{read_u16, write_u16};

/// CA、PA 和单次 CA 增量的上限；三者的合法范围都是 `1..=200`。
const ABILITY_MAX: u16 = 200;

/// 年龄上限，单位整年；十分之一年就是 `AGE_MAX * 10`。
const AGE_MAX: u16 = 100;

/// 校验 CA、PA 和单次 CA 增量：必须在 `1..=200`。
pub(crate) fn check_ability(value: u16) -> Result<(), String> {
    if !(1..=ABILITY_MAX).contains(&value) {
        return Err(format!("ability {value} is outside 1..={ABILITY_MAX}"));
    }
    Ok(())
}

/// 校验年龄：`age` 是十分之一年，必须在 `1.0..=100.0`，通过后返回 `u16`。
pub(crate) fn check_age(age: u16) -> Result<u16, String> {
    if !(10..=AGE_MAX * 10).contains(&age) {
        return Err(format!(
            "age {}.{} is outside 1.0..=100.0",
            age / 10,
            age % 10
        ));
    }
    Ok(age)
}

/// 校验 CA 和 PA：都必须 `1..=200`，且 CA 不能高于 PA。
pub(crate) fn validate_abilities(
    current_ability: u16,
    potential_ability: u16,
) -> Result<(), String> {
    check_ability(current_ability)?;
    check_ability(potential_ability)?;
    if current_ability > potential_ability {
        return Err(format!(
            "current ability {current_ability} is higher than potential ability {potential_ability}"
        ));
    }
    Ok(())
}

/// 写回 CA：用球员读取时记下的地址和人员区块偏移定位字段，新 CA 不能高于 PA，
/// 写完再读回确认。
///
/// 预览和实际写入在同一次命令行流程里，间隔很短，所以不再校验 UID、旧 CA 和对象类型。
pub(crate) fn write_player_ability(
    session: &Session,
    player: &Player,
    new_ca: u16,
) -> Result<(), String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    check_ability(new_ca)?;
    let (process, p) = (&session.process, &session.layout.player);
    let Some(shift) = player.kind else {
        return Err(format!(
            "player {}: virtual players have no ability fields",
            player.uid
        ));
    };
    let at = |offset| player.address + p.at(offset, shift);
    let potential = read_u16(process, at(p.potential_ability))?;
    if new_ca > potential {
        return Err(format!(
            "player {}: new CA {new_ca} is higher than PA {potential}",
            player.uid
        ));
    }
    let ca_at = at(p.current_ability);
    write_u16(process, ca_at, new_ca)?;
    let after = read_u16(process, ca_at)?;
    if after != new_ca {
        return Err(format!(
            "player {}: wrote CA {new_ca}, read back {after}",
            player.uid
        ));
    }
    Ok(())
}

/// 年龄小数部分按每年 365 天折算，忽略闰年；显示到一位小数时误差可接受。
const DAYS_PER_YEAR: i32 = 365;

/// 从出生日期到 `today` 的年龄，单位是十分之一年，截断到一位小数（不四舍五入）。
///
/// 已满整岁直接用上游的 [`FmDate::age_on`]；不足一年的部分按“今年生日”和“今天”
/// 在当年日历里的第几天求差，再按固定 365 天折算。出生日期晚于游戏日期时
/// `age_on` 返回 `None`。
pub(crate) fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> Result<u16, String> {
    let years = date_of_birth
        .age_on(today)
        .ok_or_else(|| "the date of birth is later than the in-game date".to_owned())?;
    let birthday = date_of_birth
        .plus_years(i64::from(today.year) - i64::from(date_of_birth.year))
        .ok_or_else(|| "the birthday is outside the supported range".to_owned())?;
    let days = i32::from(today.day_of_year()) - i32::from(birthday.day_of_year());
    let elapsed = if days < 0 { days + DAYS_PER_YEAR } else { days };
    let tenths = i32::from(years) * 10 + elapsed * 10 / DAYS_PER_YEAR;
    check_age(u16::try_from(tenths).unwrap_or(0))
}
