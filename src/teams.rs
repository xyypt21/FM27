//! 从俱乐部对象读取它自己的球队和关联球队，再取出球队 UID。
//!
//! 俱乐部本身由 [`crate::human`] 提供；这里只处理“俱乐部 → 球队”这一段，不扫描俱乐部
//! 总表，也不判断哪些俱乐部归人类经理控制。

use fmlibre_core::Session;

use crate::human::GameObject;
use crate::upstream::PointerList;
use crate::{read_u32, read_u64};

/// 球队 UID。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的偏移；每支球队
/// 都从同一个字段读自己的 UID，不依赖也不保证等于所属俱乐部的 UID。
const TEAM_UID: u64 = 0x0C;

/// 人类经理控制的所有球队 UID，包括青年队、二队等关联俱乐部；每支球队都有自己的 UID。
pub fn managed_team_uids(session: &Session) -> Result<Vec<u32>, String> {
    let mut uids = Vec::new();
    for club in crate::human::managed_clubs(session)? {
        for team in club_team_objects(session, &club)? {
            uids.push(team.uid);
        }
    }
    if uids.is_empty() {
        return Err("the human manager's clubs have no teams".to_owned());
    }
    Ok(uids)
}

/// 按对象地址读取球队：UID 在 `TEAM_UID`，不在上游 `TeamLayout` 里。
fn read_team(session: &Session, address: u64) -> Result<GameObject, String> {
    let uid = read_u32(&session.process, address + TEAM_UID)?;
    Ok(GameObject { uid, address })
}

/// 读取属于 `club` 自己的球队；每支球队都必须指回该俱乐部。
pub(crate) fn club_team_objects(
    session: &Session,
    club: &GameObject,
) -> Result<Vec<GameObject>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let list = PointerList::read(process, club.address + c.teams)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("club {}: its teams list is not a valid list", club.uid))?;
    let mut teams = Vec::new();
    for team in list.elements(process).map_err(|error| error.to_string())? {
        let owner = read_u64(process, team + t.club)?;
        if owner != club.address {
            return Err(format!(
                "club {}: team {team:#x} belongs to another club",
                club.uid
            ));
        }
        teams.push(read_team(session, team)?);
    }
    Ok(teams)
}

/// 读取俱乐部运营的其他俱乐部的球队（例如 B 队）。
///
/// 只保留两项都成立的条目：球队指向另一个俱乐部，且球队出现在那个俱乐部自己的球队
/// 列表里。列表里混入的自身球队、失效指针或重复项会跳过。
pub(crate) fn linked_team_objects(
    session: &Session,
    club: &GameObject,
) -> Result<Vec<GameObject>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Ok(Vec::new());
    };
    let list = PointerList::read_or_empty(process, club.address + offset)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            format!(
                "club {}: its linked teams list is not a valid list",
                club.uid
            )
        })?;
    let mut linked = Vec::new();
    let mut seen: Vec<u64> = Vec::new();
    for team in list.elements(process).map_err(|error| error.to_string())? {
        let Ok(owner_address) = read_u64(process, team + t.club) else {
            continue;
        };
        if owner_address == club.address {
            continue;
        }
        let Ok(owner) = crate::human::read_club(session, owner_address) else {
            continue;
        };
        let Ok(owner_teams) = club_team_objects(session, &owner) else {
            continue;
        };
        if !owner_teams.iter().any(|other| other.address == team) {
            continue;
        }
        if seen.contains(&team) {
            continue;
        }
        let Ok(team) = read_team(session, team) else {
            continue;
        };
        seen.push(team.address);
        linked.push(team);
    }
    Ok(linked)
}
