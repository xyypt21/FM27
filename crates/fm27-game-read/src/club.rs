//! 俱乐部与球队的定向读取：俱乐部身份、人类经理的俱乐部、俱乐部的球队和关联球队。
//!
//! 读取从游戏自己保存的指针开始（训练经理的经理列表、俱乐部的球队列表），
//! 每一步都校验指针，并限制数量，因此不会扫描整张表。

use fmlibre_core::{Manager, PointerList, Session, is_name_like, read_fm_string};
use fmlibre_mem::is_user_pointer;

use crate::GameRead;

/// 存档中最多允许列出的经理数量；超过这个数量说明训练经理不是编辑器能理解的对象。
const MOST_MANAGERS: u64 = 64;
/// 成长工具读取单个俱乐部时允许的最大球队数量；实际俱乐部通常只有几支球队。
const MOST_TEAMS: u64 = 16;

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
        if session.team_objects_at(club.address, club.uid).is_ok_and(|teams| !teams.is_empty()) {
            clubs.push(club);
        }
    }
    if clubs.is_empty() && first != last {
        return Err("the training manager's clubs are not ones the editor understands".to_owned());
    }
    Ok(clubs)
}

/// 读取位于 `club`、UID 为 `uid` 的俱乐部的球队；每支球队都必须指回该俱乐部。
pub(crate) fn team_objects_at(session: &Session, club: u64, uid: u32) -> Result<Vec<u64>, String> {
    let (c, t) = (&session.layout.club, &session.layout.team);
    let not_a_club = || format!("the object is not the club with UID {uid}");
    if !is_user_pointer(club) || session.process.read_u32(club + c.uid).map_err(|error| error.to_string())? != uid {
        return Err(not_a_club());
    }
    let Some(list) = PointerList::read(&session.process, club + c.teams).map_err(|error| error.to_string())? else {
        return Ok(Vec::new());
    };
    if list.len() > MOST_TEAMS {
        return Err(not_a_club());
    }
    let teams = list.elements(&session.process).map_err(|error| error.to_string())?;
    for &team in &teams {
        if !is_user_pointer(team) || session.process.read_u64(team + t.club).map_err(|error| error.to_string())? != club
        {
            return Err(not_a_club());
        }
    }
    Ok(teams)
}

/// 读取该俱乐部运营的其他俱乐部的高级球队（例如 B 队），返回球队地址。
pub(crate) fn linked_team_addresses(session: &Session, club: u64) -> Vec<u64> {
    let (c, t) = (&session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Vec::new();
    };
    let Ok(Some(list)) = PointerList::read(&session.process, club + offset) else {
        return Vec::new();
    };
    if list.len() > MOST_TEAMS {
        return Vec::new();
    }
    let Ok(entries) = list.elements(&session.process) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter(|&team| {
            if !is_user_pointer(team) {
                return false;
            }
            let Ok(owner) = session.process.read_u64(team + t.club) else {
                return false;
            };
            is_user_pointer(owner)
                && owner != club
                && session.process.read_u32(owner + c.uid).is_ok_and(|uid| uid != 0)
                && PointerList::read(&session.process, owner + c.teams).ok().flatten().is_some_and(|own| {
                    own.len() <= MOST_TEAMS && own.elements(&session.process).is_ok_and(|teams| teams.contains(&team))
                })
        })
        .collect()
}
