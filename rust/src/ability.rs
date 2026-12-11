//! 底层内存读写、CA/PA/年龄校验和年龄计算。
//!
//! 读取只沿游戏自己的指针进行，不扫描俱乐部总表、球员总表或插件内存。
//! 这里不依赖本 crate 的其他模块，是 `players` 和 `human` 的公共底层。
//! CA 写入在 `players::write_player_ability`，这里只提供它需要的读写原语和校验。
//!
//! 宽度必须和字段一致：用 4 字节读指针会截断，用 8 字节读 UID 会把后面的字段一起
//! 读进来。写回只写 2 字节，避免碰到相邻字段。
//!
//! 年龄以十分之一年为单位，截断到一位小数；不足一年的部分统一按 365 天折算，
//! 忽略闰年。这个近似只影响小数部分，显示到一位小数时误差可接受。

use fmlibre_core::FmDate;
use fmlibre_mem::Process;

/// CA、PA 和单次 CA 增量的上限；三者的合法范围都是 `1..=200`。
const ABILITY_MAX: u16 = 200;

/// 年龄上限，单位整年；十分之一年就是 `AGE_MAX * 10`。
const AGE_MAX: u16 = 100;

/// 读取 2 字节，按小端拼成 `u16`。
///
/// 上游只提供按字节读取，所以拼接放在这里；失败时返回带绝对地址的错误。
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String> {
    // 上游只提供按字节读取，小端拼接放在这里。
    let bytes = process
        .read_bytes(at, 2)
        .map_err(|error| format!("could not read {at:#x}: {error}"))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// 读取 4 字节。
///
/// 用于 UID 这类固定宽度字段；不要用来读指针，否则会截断高 32 位。
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String> {
    // 上游的错误只有偏移，这里补上绝对地址，方便定位。
    process
        .read_u32(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}

/// 读取 8 字节。
///
/// 用于对象地址和指针；不要用来读 UID，否则会把后面的字段一起读进来。
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String> {
    process
        .read_u64(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}

/// 写入 2 字节，按小端拆开。
///
/// 只给 CA 写入使用；调用方必须保证地址在可写内存里，且不会碰到相邻字段。
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String> {
    // 只写 2 字节，避免碰到相邻字段。
    process
        .write_bytes(at, &value.to_le_bytes())
        .map_err(|error| format!("could not write {at:#x}: {error}"))
}

/// 校验 CA、PA 和单次 CA 增量：必须在 `1..=200`。
///
/// 读取球员、计算增长和写回 CA 都走这个范围，避免把明显错误的数值带进内存。
pub(crate) fn check_ability(value: u16) -> Result<(), String> {
    if !(1..=ABILITY_MAX).contains(&value) {
        return Err(format!("ability {value} is outside 1..={ABILITY_MAX}"));
    }
    Ok(())
}

/// 校验年龄：`age` 是十分之一年，必须在 `1.0..=100.0`，通过后返回 `u16`。
///
/// 年龄计算最后也经过这里，所以 `age_in_tenths` 的输出一定是合法值。
pub(crate) fn check_age(age: u16) -> Result<u16, String> {
    // AGE_MAX 是整年，先换算成十分之一年再比较。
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
///
/// 读取球员时用一次，保证显示出来的能力值前后一致；写回前还会单独检查新 CA 和 PA。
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
