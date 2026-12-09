//! 球队相关读取：俱乐部自己的球队、关联球队、球队所属俱乐部，以及球队 UID。
//!
//! 哪些球队归人类经理控制由 [`crate::human::managed_teams`] 决定；这里只处理球队对象本身。

use fmlibre_core::Session;

use crate::human::{GameObject, managed_teams, read_club};
use crate::upstream::PointerList;
use crate::{read_u32, read_u64};

/// 球队 UID。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的偏移；每支球队
/// 都从同一个字段读自己的 UID，不依赖也不保证等于所属俱乐部的 UID。
const TEAM_UID: u64 = 0x0C;

/// 人类经理控制的所有球队 UID，包括青年队、二队等关联球队；每支球队都有自己的 UID。
pub fn managed_team_uids(session: &Session) -> Result<Vec<u32>, String> {
    Ok(managed_teams(session)?
        .into_iter()
        .map(|team| team.uid)
        .collect())
}

/// 人类经理控制的所有球队所属的俱乐部，按俱乐部地址去重。
pub fn managed_clubs(session: &Session) -> Result<Vec<GameObject>, String> {
    let mut clubs: Vec<GameObject> = Vec::new();
    for team in managed_teams(session)? {
        let club = team_club(session, &team)?;
        if !clubs.iter().any(|seen| seen.address == club.address) {
            clubs.push(club);
        }
    }
    Ok(clubs)
}

/// 按球队对象解析它所属的俱乐部。
pub fn team_club(session: &Session, team: &GameObject) -> Result<GameObject, String> {
    let owner = read_u64(&session.process, team.address + session.layout.team.club)?;
    read_club(session, owner)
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
        let Ok(owner) = read_club(session, owner_address) else {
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
