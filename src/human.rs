//! 从训练经理的列表读取人类经理执教的俱乐部。

use fmlibre_core::{Manager, Session};
use fmlibre_mem::is_user_pointer;

/// 训练经理最多为多少名人类经理保存记录；超出的列表按异常处理。
const MOST_MANAGERS: u64 = 64;

/// 人类经理执教的俱乐部：UID 和对象地址。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Club {
    pub uid: u32,
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 从训练经理的经理列表读取人类经理执教的俱乐部，按 UID 去重。
pub fn human_clubs(session: &Session) -> Result<Vec<Club>, String> {
    let familiarity = session
        .layout
        .familiarity
        .as_ref()
        .ok_or("this build does not place the training manager")?;
    let place = session
        .manager_place(Manager::Training)
        .ok_or("the training manager was not found")?;
    let process = &session.process;
    let read = |at: u64| {
        process
            .read_u64(at)
            .map_err(|error| format!("could not read {at:#x}: {error}"))
    };

    let manager = read(session.plugin.base + place.rva)?;
    if !is_user_pointer(manager) {
        return Err(format!(
            "the training manager at {manager:#x} is not a user pointer"
        ));
    }
    let begin = read(manager + familiarity.managers)?;
    let end = read(manager + familiarity.managers + 8)?;
    if !is_user_pointer(begin)
        || end < begin
        || !(end - begin).is_multiple_of(8)
        || end - begin > 8 * MOST_MANAGERS
    {
        return Err(format!(
            "the training manager's keeper list {begin:#x}..{end:#x} is not a list of managers"
        ));
    }

    let mut clubs: Vec<Club> = Vec::new();
    for at in (begin..end).step_by(8) {
        let keeper = read(at)?;
        if !is_user_pointer(keeper) {
            return Err(format!(
                "the keeper at {at:#x} is not a user pointer ({keeper:#x})"
            ));
        }
        let address = read(keeper + familiarity.club)?;
        if !is_user_pointer(address) {
            return Err(format!("the keeper at {at:#x} has no club ({address:#x})"));
        }
        let uid = process
            .read_u32(address + session.layout.club.uid)
            .map_err(|error| format!("could not read the club UID at {address:#x}: {error}"))?;
        if uid == 0 {
            return Err(format!("the club at {address:#x} has UID zero"));
        }
        if !clubs.iter().any(|club| club.uid == uid) {
            clubs.push(Club { uid, address });
        }
    }

    if clubs.is_empty() {
        return Err("the training manager keeps no human club (is a save loaded?)".to_owned());
    }
    Ok(clubs)
}
