//! 先用 RTTI 类名确认对象类型，再按类选择人员区块偏移：普通球员用 0，球员兼教练用
//! `0xF8`。类名不对或字段读不出都返回错误，由调用方决定如何终止。
//!
//! 上游公开的 `read_players` 要先扫完整球员表，`read_player_details` 又要先有
//! `PlayerSummary`；这两个工具只需要球队名单里的单个对象，所以字段读取留在这里。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{FmDate, Session, read_name_entry};

use crate::read::{read_u16, read_u32, read_u64};

/// 普通球员的类名，人员区块用偏移 0。
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";

/// 球员兼教练的类名，人员区块前面多一块，字段整体偏移 `0xF8`。
const PLAYER_COACH_CLASS: &str = "db::ACTUAL_PLAYER_AND_NON_PLAYER";

/// 名单里读出的球员；只包含这个工具需要的字段。
#[derive(Debug, Clone)]
pub(crate) struct Player {
    pub uid: u32,
    pub first_name: String,
    pub last_name: String,
    pub date_of_birth: FmDate,
    pub current_ability: u16,
    pub potential_ability: i16,
}

/// 把 `object` 当作球员读取：先按 RTTI 类名选择偏移，再读取字段。
///
/// 类名不是这两种球员、或任一字段读不出时返回错误。
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Player, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let class = class_of(process, &session.plugin, object)
        .ok_or_else(|| format!("player object {object:#x}: could not read the class"))?;
    let player_class = mangled(PLAYER_CLASS);
    let coach_class = mangled(PLAYER_COACH_CLASS);
    let shift = if class == player_class {
        0
    } else if class == coach_class {
        0xF8
    } else {
        return Err(format!(
            "player object {object:#x} has an unexpected class {class}"
        ));
    };
    let at = |offset: u64| object + p.at(offset, shift);
    let uid = read_u32(process, at(p.uid))
        .map_err(|error| format!("player object {object:#x}: could not read the UID: {error}"))?;
    let name = |offset: u64, which: &str| -> Result<String, String> {
        let pointer = read_u64(process, at(offset)).map_err(|error| {
            format!("player object {object:#x}: could not read the {which} name: {error}")
        })?;
        read_name_entry(process, pointer)
            .ok_or_else(|| format!("player object {object:#x}: could not read the {which} name"))
    };
    let first_name = name(p.first_name, "first")?;
    let last_name = name(p.last_name, "last")?;
    let date_of_birth = FmDate::from_raw(
        read_u16(process, at(p.date_of_birth)).map_err(|error| {
            format!("player object {object:#x}: could not read the date of birth: {error}")
        })?,
        read_u16(process, at(p.date_of_birth + 2)).map_err(|error| {
            format!("player object {object:#x}: could not read the date of birth: {error}")
        })?,
    )
    .ok_or_else(|| format!("player object {object:#x}: the date of birth is empty"))?;
    let current_ability = read_u16(process, at(p.current_ability)).map_err(|error| {
        format!("player object {object:#x}: could not read the current ability: {error}")
    })?;
    let potential_ability = read_u16(process, at(p.potential_ability)).map_err(|error| {
        format!("player object {object:#x}: could not read the potential ability: {error}")
    })?;
    Ok(Player {
        uid,
        first_name,
        last_name,
        date_of_birth,
        current_ability,
        potential_ability: potential_ability as i16,
    })
}
