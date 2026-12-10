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
    /// 球员对象地址；只在本次进程内有效，写回 CA 时使用。
    pub address: u64,
    /// 对象类型；`read_player` 不会返回虚拟球员。
    pub kind: &'static str,
    /// 年龄，单位十分之一年，例如 `230` 表示 23.0 岁。
    pub age: u16,
    pub current_ability: u16,
    pub potential_ability: u16,
}

/// 名单里可能出现的球员对象类型，按 RTTI 类名区分；只在读取时用来选择字段偏移。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayerKind {
    /// 普通球员，人员区块用偏移 0。
    Actual,
    /// 球员兼教练，人员区块偏移 `0xF8`。
    Coach,
    /// 虚拟球员（灰人），没有真实能力字段。
    Virtual,
}

impl PlayerKind {
    /// 写进 `Player.kind` 的短名称。
    fn as_str(self) -> &'static str {
        match self {
            Self::Actual => "actual",
            Self::Coach => "coach",
            Self::Virtual => "virtual",
        }
    }

    /// 人员区块偏移；虚拟球员没有可读字段，返回 `None`。
    fn shift(self) -> Option<u64> {
        match self {
            Self::Actual => Some(0),
            Self::Coach => Some(0xF8),
            Self::Virtual => None,
        }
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
/// 灰人没有真实能力字段，直接返回 `None`；其他类名不对或字段读不出时返回错误。
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Option<Player>, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let kind = player_kind(session, object)?;
    let Some(shift) = kind.shift() else {
        return Ok(None);
    };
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
    let age =
        age_in_tenths(date_of_birth, today).map_err(|error| format!("player {uid}: {error}"))?;
    validate_abilities(current_ability, potential_ability)
        .map_err(|error| format!("player {uid}: {error}"))?;
    Ok(Some(Player {
        name: format!("{first_name} {last_name}"),
        uid,
        address: object,
        kind: kind.as_str(),
        age,
        current_ability,
        potential_ability,
    }))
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

/// 带校验地写回 CA：地址上的 UID 和 CA 都必须还是计划时的值，新 CA 不能高于 PA，
/// 写完再读回确认。
///
/// 用于预览和实际写入之间可能隔了一段时间的场景，避免名单或 CA 变化后写错人。
pub fn write_player_ability(
    session: &Session,
    object: u64,
    expected_uid: u32,
    expected_ca: u16,
    new_ca: u16,
) -> Result<(), String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    check_ability(new_ca)?;
    let at = prepare_ca_write(session, object, expected_uid, expected_ca, new_ca)?;
    write_u16(&session.process, at, new_ca)?;
    let after = read_u16(&session.process, at)?;
    if after != new_ca {
        return Err(format!(
            "player {expected_uid}: wrote CA {new_ca}, read back {after}"
        ));
    }
    Ok(())
}

/// 确认对象、UID、旧 CA 和 PA 都符合计划，返回 CA 的地址；不写入内存。
fn prepare_ca_write(
    session: &Session,
    object: u64,
    expected_uid: u32,
    expected_ca: u16,
    new_ca: u16,
) -> Result<u64, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let Some(shift) = player_kind(session, object)?.shift() else {
        return Err(format!(
            "player object {object:#x}: virtual players have no ability fields"
        ));
    };
    let at = |offset| object + p.at(offset, shift);
    let uid = read_u32(process, at(p.uid))?;
    if uid != expected_uid {
        return Err(format!(
            "player object {object:#x}: expected UID {expected_uid}, found {uid}"
        ));
    }
    let ca_at = at(p.current_ability);
    let ca = read_u16(process, ca_at)?;
    if ca != expected_ca {
        return Err(format!(
            "player {expected_uid}: expected CA {expected_ca}, found {ca}"
        ));
    }
    let potential = read_u16(process, at(p.potential_ability))?;
    if new_ca > potential {
        return Err(format!(
            "player {expected_uid}: new CA {new_ca} is higher than PA {potential}"
        ));
    }
    Ok(ca_at)
}
