//! 先用 RTTI 类名确认对象类型，再按类选择人员区块偏移：普通球员用 0，球员兼教练用
//! `0xF8`。类名不对或字段读不出都返回错误，由调用方决定如何终止。
//!
//! 关联球队名单里还会出现没有真实能力字段的虚拟球员（灰人），用
//! [`player_kind`] 归类后由调用方跳过。
//!
//! 上游公开的 `read_players` 要先扫完整球员表，`read_player_details` 又要先有
//! `PlayerSummary`；这两个工具只需要球队名单里的单个对象，所以字段读取留在这里。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{FmDate, Session, read_name_entry};

use crate::{check_ability, check_age, read_u16, read_u32, read_u64, write_u16};

/// 普通球员的类名，人员区块用偏移 0。
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";

/// 球员兼教练的类名，人员区块前面多一块，字段整体偏移 `0xF8`。
const PLAYER_COACH_CLASS: &str = "db::ACTUAL_PLAYER_AND_NON_PLAYER";

/// 虚拟球员（灰人）的类名；名单里可能出现，但没有真实能力字段。
const VIRTUAL_PLAYER_CLASS: &str = "db::VIRTUAL_PLAYER";

/// 名单里读出的球员；只包含这个工具需要的字段，可以直接显示。
#[derive(Debug, Clone)]
pub struct Player {
    /// 名和姓用空格连接。
    pub name: String,
    pub uid: u32,
    /// 年龄，单位十分之一年，例如 `230` 表示 23.0 岁。
    pub age: u16,
    pub current_ability: u16,
    pub potential_ability: u16,
}

/// 名单里可能出现的球员对象类型，按 RTTI 类名区分。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayerKind {
    /// 普通球员，人员区块用偏移 0。
    Actual,
    /// 球员兼教练，人员区块偏移 `0xF8`。
    Coach,
    /// 虚拟球员（灰人），没有真实能力字段。
    Virtual,
}

impl PlayerKind {
    /// 人员区块偏移；虚拟球员没有可读字段，返回错误。
    fn shift(self, object: u64) -> Result<u64, String> {
        match self {
            Self::Actual => Ok(0),
            Self::Coach => Ok(0xF8),
            Self::Virtual => Err(format!(
                "player object {object:#x}: virtual players have no ability fields"
            )),
        }
    }

    /// 是否是虚拟球员（灰人）。
    pub(crate) fn is_virtual(self) -> bool {
        matches!(self, Self::Virtual)
    }
}

/// 读 RTTI 类名并归类；读不出或不是已知的球员类都返回错误。
pub(crate) fn player_kind(session: &Session, object: u64) -> Result<PlayerKind, String> {
    let class = class_of(&session.process, &session.plugin, object)
        .ok_or_else(|| format!("player object {object:#x}: could not read the class"))?;
    if class == mangled(PLAYER_CLASS) {
        return Ok(PlayerKind::Actual);
    }
    if class == mangled(PLAYER_COACH_CLASS) {
        return Ok(PlayerKind::Coach);
    }
    if class == mangled(VIRTUAL_PLAYER_CLASS) {
        return Ok(PlayerKind::Virtual);
    }
    Err(format!(
        "player object {object:#x} has an unexpected class {class}"
    ))
}

/// 把 `object` 当作球员读取：先按 RTTI 类名选择偏移，再读取字段。
///
/// 类名不是这两种球员、或任一字段读不出时返回错误。
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Player, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let shift = player_kind(session, object)?.shift(object)?;
    let at = |offset: u64| object + p.at(offset, shift);
    let uid = read_u32(process, at(p.uid))?;
    let first_name = read_name_entry(process, read_u64(process, at(p.first_name))?)
        .ok_or_else(|| format!("player object {object:#x}: could not read the first name"))?;
    let last_name = read_name_entry(process, read_u64(process, at(p.last_name))?)
        .ok_or_else(|| format!("player object {object:#x}: could not read the last name"))?;
    let date_of_birth = FmDate::from_raw(
        read_u16(process, at(p.date_of_birth))?,
        read_u16(process, at(p.date_of_birth + 2))?,
    )
    .ok_or_else(|| format!("player object {object:#x}: the date of birth is empty"))?;
    let today = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    let current_ability = read_u16(process, at(p.current_ability))?;
    let potential_ability = read_u16(process, at(p.potential_ability))?;
    let age = validate(
        age_in_tenths(date_of_birth, today),
        current_ability,
        potential_ability,
    )
    .map_err(|error| format!("player {uid}: {error}"))?;
    Ok(Player {
        name: format!("{first_name} {last_name}"),
        uid,
        age,
        current_ability,
        potential_ability,
    })
}

/// 从出生日期到 `today` 的年龄，单位是十分之一年，截断到一位小数（不四舍五入）。
///
/// 用“今年生日”和“今天”在当年日历里的第几天求差；生日还没到时补一整年。
/// 返回值可能为负（出生日期晚于游戏日期），取值范围由 [`validate`] 检查。
fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> i32 {
    let birthday_passed = (today.month, today.day) >= (date_of_birth.month, date_of_birth.day);
    let years = i32::from(today.year) - i32::from(date_of_birth.year) - i32::from(!birthday_passed);
    let birthday = FmDate {
        year: today.year,
        month: date_of_birth.month,
        day: date_of_birth.day,
    };
    let year_days = i32::from(
        FmDate {
            year: today.year,
            month: 12,
            day: 31,
        }
        .day_of_year(),
    );
    let days = i32::from(today.day_of_year()) - i32::from(birthday.day_of_year());
    let elapsed = if days < 0 { days + year_days } else { days };
    years * 10 + elapsed * 10 / year_days
}

/// 校验读出的年龄、CA 和 PA：年龄 1.0 到 100.0 岁，CA/PA 1 到 200，且 CA 不能高于 PA。
///
/// 通过后返回十分之一年的年龄。未来出生日期算出的负数年龄也在这里拒绝。
fn validate(age: i32, current_ability: u16, potential_ability: u16) -> Result<u16, String> {
    let age = check_age(u16::try_from(age).unwrap_or(0))?;
    check_ability(current_ability)?;
    check_ability(potential_ability)?;
    if current_ability > potential_ability {
        return Err(format!(
            "current ability {current_ability} is higher than potential ability {potential_ability}"
        ));
    }
    Ok(age)
}

/// 把 `object` 的当前能力改为 `ability`。CA 位于人员区块之前，偏移不受类名影响，
/// 但仍先校验对象确实是球员。
pub(crate) fn write_current_ability(
    session: &Session,
    object: u64,
    ability: u16,
) -> Result<(), String> {
    let p = &session.layout.player;
    let shift = player_kind(session, object)?.shift(object)?;
    write_u16(
        &session.process,
        object + p.at(p.current_ability, shift),
        ability,
    )
}

#[cfg(test)]
mod tests;
