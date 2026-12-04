//! 从俱乐部对象本身读取身份，以及人类经理执教的俱乐部。

use fmlibre_core::{Manager, Session, is_name_like, read_fm_string};
use fmlibre_mem::is_user_pointer;

use crate::squad::team_objects_at;

/// 存档中最多允许列出的经理数量；超过这个数量说明训练经理不是编辑器能理解的对象。
const MOST_MANAGERS: u64 = 64;

/// 俱乐部对象自身记录的俱乐部身份：UID、名称和地址；读取时不经过俱乐部总表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubIdentity {
    pub uid: u32,
    pub name: String,
    pub address: u64,
}

/// 读取位于 `address` 的俱乐部，不经过俱乐部总表；对象不是俱乐部时返回 `None`。
pub(crate) fn club_at(session: &Session, address: u64) -> Option<ClubIdentity> {
    let c = &session.layout.club;
    if !is_user_pointer(address) {
        return None;
    }
    let uid = session.process.read_u32(address + c.uid).ok().filter(|&uid| uid != 0)?;
    let name = read_fm_string(&session.process, session.process.read_u64(address + c.name).ok()?)?;
    is_name_like(&name).then_some(ClubIdentity { uid, name, address })
}

/// 从训练经理的列表读取人类经理执教的俱乐部，只保留拥有自己球队的俱乐部。仅读取内存。
pub(crate) fn human_clubs(session: &Session) -> Result<Vec<ClubIdentity>, String> {
    let familiarity = session.layout.familiarity.as_ref().ok_or("this build does not place the training manager")?;
    let place = session.manager_place(Manager::Training).ok_or("the training manager was not found")?;
    let process = &session.process;
    let root = process.read_u64(session.plugin.base + place.rva).map_err(|error| error.to_string())?;
    if !is_user_pointer(root) {
        return Err("the training manager's pointer is not one the editor understands".to_owned());
    }
    let first = process.read_u64(root + familiarity.managers).map_err(|error| error.to_string())?;
    let last = process.read_u64(root + familiarity.managers + 8).map_err(|error| error.to_string())?;
    if !is_user_pointer(first) || last < first || last - first > 8 * MOST_MANAGERS {
        return Err("the training manager's list of managers is not one the editor understands".to_owned());
    }
    let mut clubs: Vec<ClubIdentity> = Vec::new();
    for at in (first..last).step_by(8) {
        let Ok(keeper) = process.read_u64(at) else {
            continue;
        };
        if !is_user_pointer(keeper) {
            continue;
        }
        let Ok(address) = process.read_u64(keeper + familiarity.club) else {
            continue;
        };
        let Some(club) = club_at(session, address) else {
            continue;
        };
        if clubs.iter().any(|seen| seen.address == club.address) {
            continue;
        }
        // 俱乐部会列出自己的球队，调用方随后会遍历这些球队。
        if team_objects_at(session, club.address, club.uid).is_ok_and(|teams| !teams.is_empty()) {
            clubs.push(club);
        }
    }
    if clubs.is_empty() && first != last {
        return Err("the training manager's clubs are not ones the editor understands".to_owned());
    }
    Ok(clubs)
}
