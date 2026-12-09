//! 先用 RTTI 类名确认对象类型，再按类选择人员区块偏移：普通球员用 0，球员兼教练用
//! `0xF8`。类名不对或字段读不出都返回错误，由调用方决定如何终止。
//!
//! 关联球队名单里还会出现没有真实能力字段的虚拟球员（灰人），用
//! [`is_virtual_player`] 识别后由调用方跳过。
//!
//! 上游公开的 `read_players` 要先扫完整球员表，`read_player_details` 又要先有
//! `PlayerSummary`；这两个工具只需要球队名单里的单个对象，所以字段读取留在这里。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{FmDate, Session, read_name_entry};

use crate::{read_u16, read_u32, read_u64, write_u16};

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
    pub date_of_birth: FmDate,
    pub current_ability: u16,
    pub potential_ability: u16,
}

/// 按 RTTI 类名返回人员区块偏移：普通球员 0，球员兼教练 `0xF8`。
fn shift_of(session: &Session, object: u64) -> Result<u64, String> {
    let process = &session.process;
    let class = class_of(process, &session.plugin, object)
        .ok_or_else(|| format!("player object {object:#x}: could not read the class"))?;
    if class == mangled(PLAYER_CLASS) {
        return Ok(0);
    }
    if class == mangled(PLAYER_COACH_CLASS) {
        return Ok(0xF8);
    }
    Err(format!(
        "player object {object:#x} has an unexpected class {class}"
    ))
}

/// 对象是否是虚拟球员（灰人）。这类对象没有真实能力字段，读取名单时跳过。
pub(crate) fn is_virtual_player(session: &Session, object: u64) -> bool {
    class_of(&session.process, &session.plugin, object).as_deref()
        == Some(mangled(VIRTUAL_PLAYER_CLASS).as_str())
}

/// 把 `object` 当作球员读取：先按 RTTI 类名选择偏移，再读取字段。
///
/// 类名不是这两种球员、或任一字段读不出时返回错误。
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Player, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let shift = shift_of(session, object)?;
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
    let current_ability = read_u16(process, at(p.current_ability))?;
    let potential_ability = read_u16(process, at(p.potential_ability))?;
    if !(1..=200).contains(&current_ability) {
        return Err(format!(
            "player object {object:#x}: current ability {current_ability} is outside 1..=200"
        ));
    }
    if !(1..=200).contains(&potential_ability) {
        return Err(format!(
            "player object {object:#x}: potential ability {potential_ability} is outside 1..=200"
        ));
    }
    Ok(Player {
        name: format!("{first_name} {last_name}"),
        uid,
        date_of_birth,
        current_ability,
        potential_ability,
    })
}

/// 把 `object` 的当前能力改为 `ability`。CA 位于人员区块之前，偏移不受类名影响，
/// 但仍先校验对象确实是球员。
pub(crate) fn write_current_ability(
    session: &Session,
    object: u64,
    ability: u16,
) -> Result<(), String> {
    let p = &session.layout.player;
    let shift = shift_of(session, object)?;
    write_u16(
        &session.process,
        object + p.at(p.current_ability, shift),
        ability,
    )
}
