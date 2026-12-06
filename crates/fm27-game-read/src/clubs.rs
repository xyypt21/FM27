//! 从训练经理的列表读取人类经理执教的俱乐部。

use fmlibre_core::{Manager, Session};
use fmlibre_mem::is_user_pointer;

/// 俱乐部的身份：UID 和对象地址；读取时不经过俱乐部总表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubIdentity {
    pub uid: u32,
    pub address: u64,
}

/// 从训练经理的列表读取人类经理执教的俱乐部。仅读取内存。
pub(crate) fn human_club(session: &Session) -> Result<Option<ClubIdentity>, String> {
    let familiarity = session.layout.familiarity.as_ref().ok_or("this build does not place the training manager")?;
    let place = session.manager_place(Manager::Training).ok_or("the training manager was not found")?;
    let process = &session.process;
    let read = |at: u64| process.read_u64(at).map_err(|error| error.to_string());

    let root = read(session.plugin.base + place.rva)?;
    if !is_user_pointer(root) {
        return Err("the training manager's pointer is not one the editor understands".to_owned());
    }
    let begin = read(root + familiarity.managers)?;
    let end = read(root + familiarity.managers + 8)?;
    if begin == 0 && end == 0 {
        return Ok(None);
    }
    if !is_user_pointer(begin) || !is_user_pointer(end) {
        return Err("the training manager's keeper list is not one the editor understands".to_owned());
    }
    match end.checked_sub(begin) {
        Some(0) => return Ok(None),
        Some(8) => {}
        _ => return Err("the training manager's keeper list does not hold exactly one club".to_owned()),
    }

    let keeper = read(begin)?;
    if !is_user_pointer(keeper) {
        return Err("the training manager's keeper is not one the editor understands".to_owned());
    }
    let address = read(keeper + familiarity.club)?;
    if !is_user_pointer(address) {
        return Err("the training manager's club is not one the editor understands".to_owned());
    }
    let uid = session.process.read_u32(address + session.layout.club.uid).map_err(|error| error.to_string())?;
    if uid == 0 {
        return Err("the training manager's club is not one the editor understands".to_owned());
    }
    Ok(Some(ClubIdentity { uid, address }))
}
