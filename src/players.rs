//! 从一个球员对象地址读取工具需要的字段。
//!
//! 人员区块按 layout 的固定偏移读取（shift 为 0）：球队名单里是普通球员，不使用
//! 为球员兼教练准备的 `0xF8` 偏移。这里只负责定位字段、解释 PA、把异常交给调用方。
//!
//! 上游公开的 `read_players` 要先扫完整球员表，`read_player_details` 又要先有
//! `PlayerSummary`；这两个工具只需要球队名单里的单个对象，所以字段读取留在这里。

use fmlibre_core::{FmDate, Session, read_name_entry};
use fmlibre_mem::is_user_pointer;

use crate::read::{read_u16, read_u32, read_u64};

/// 名单里读出的球员；只包含这个工具需要的字段。
#[derive(Debug, Clone)]
pub(crate) struct Player {
    pub uid: u32,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub date_of_birth: Option<FmDate>,
    pub current_ability: u16,
    pub potential_ability: i16,
}

/// 把 `object` 当作球员读取，人员区块按固定偏移读取。
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    warn: &mut dyn FnMut(String),
) -> Option<Player> {
    let (process, p) = (&session.process, &session.layout.player);
    if !is_user_pointer(object) {
        warn(format!("player object {object:#x}: not a user pointer"));
        return None;
    }
    let at = |offset: u64| object + p.at(offset, 0);
    let uid = match read_u32(process, at(p.uid)) {
        Ok(uid) if uid != 0 => uid,
        Ok(_) => {
            warn(format!("player object {object:#x}: UID is zero"));
            return None;
        }
        Err(error) => {
            warn(format!(
                "player object {object:#x}: could not read the UID: {error}"
            ));
            return None;
        }
    };
    let u16_at = |offset: u64| read_u16(process, at(offset)).ok();
    let u64_at = |offset: u64| read_u64(process, at(offset)).unwrap_or(0);
    let (Some(birth_day), Some(birth_year)) =
        (u16_at(p.date_of_birth), u16_at(p.date_of_birth + 2))
    else {
        warn(format!("player {uid}: could not read the date of birth"));
        return None;
    };
    let Some(current_ability) = u16_at(p.current_ability) else {
        warn(format!("player {uid}: could not read the current ability"));
        return None;
    };
    let Some(potential_ability) = u16_at(p.potential_ability) else {
        warn(format!(
            "player {uid}: could not read the potential ability"
        ));
        return None;
    };
    Some(Player {
        uid,
        first_name: read_name_entry(process, u64_at(p.first_name)),
        last_name: read_name_entry(process, u64_at(p.last_name)),
        date_of_birth: FmDate::from_raw(birth_day, birth_year),
        current_ability,
        potential_ability: potential_ability as i16,
    })
}
