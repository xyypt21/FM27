//! 从俱乐部与球队自己的列表读取球队和名单，不经过俱乐部总表或球员总表。

use std::collections::HashMap;

use fmlibre_core::{MoveError, Session};
use fmlibre_mem::is_user_pointer;

use crate::players::{TeamPlayer, read_player};
use crate::pointer_list::PointerList;

/// 一个俱乐部最多允许的球队数；俱乐部通常只有几支。
const MOST_TEAMS: u64 = 16;

/// 读取位于 `club`、UID 为 `uid` 的俱乐部的球队；每支球队都必须指回该俱乐部。
pub(crate) fn team_objects_at(session: &Session, club: u64, uid: u32) -> Result<Vec<u64>, MoveError> {
    let (c, t) = (&session.layout.club, &session.layout.team);
    let not_a_club = || MoveError::NotAClub { uid };
    if !is_user_pointer(club) || session.process.read_u32(club + c.uid)? != uid {
        return Err(not_a_club());
    }
    let Some(list) = PointerList::read(&session.process, club + c.teams)? else {
        return Ok(Vec::new());
    };
    if list.len() > MOST_TEAMS {
        return Err(not_a_club());
    }
    let teams = list.elements(&session.process)?;
    for &team in &teams {
        if !is_user_pointer(team) || session.process.read_u64(team + t.club)? != club {
            return Err(not_a_club());
        }
    }
    Ok(teams)
}

/// 读取球队名单中的球员，从球员对象直接读取，不经过游戏的球员总表。
pub(crate) fn team_players(session: &Session, team: u64) -> Result<Vec<TeamPlayer>, MoveError> {
    let Some(list) = PointerList::read(&session.process, team + session.layout.team.players)? else {
        return Ok(Vec::new());
    };
    let objects = list.elements(&session.process)?;
    let mut shifts: HashMap<u64, u64> = HashMap::new();
    Ok(objects
        .into_iter()
        .filter_map(|object| {
            read_player(&session.process, &session.layout.player, &session.layout.contract, object, &mut shifts)
        })
        .collect())
}

/// 该俱乐部运营的其他俱乐部的高级球队（例如 B 队），返回球队地址。
pub(crate) fn linked_team_addresses(session: &Session, club: u64) -> Vec<u64> {
    linked_team_entries(session, club).into_iter().map(|(team, ..)| team).collect()
}

/// 每个关联球队的地址、所属俱乐部地址与 UID、以及它在所属俱乐部球队列表中的位置。
/// 只保留三项都成立的条目：球队指向一个俱乐部，该俱乐部有 UID，且球队在自己俱乐部的列表里。
fn linked_team_entries(session: &Session, club: u64) -> Vec<(u64, u64, u32, usize)> {
    let (c, t) = (&session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Vec::new();
    };
    let entries = match PointerList::read(&session.process, club + offset) {
        Ok(Some(list)) if list.len() <= MOST_TEAMS => list.elements(&session.process).unwrap_or_default(),
        _ => return Vec::new(),
    };
    let mut linked: Vec<(u64, u64, u32, usize)> = Vec::new();
    for team in entries {
        let Some(owner) = is_user_pointer(team)
            .then(|| session.process.read_u64(team + t.club).ok())
            .flatten()
            .filter(|&owner| is_user_pointer(owner) && owner != club)
        else {
            continue;
        };
        let Some(uid) = session.process.read_u32(owner + c.uid).ok().filter(|&uid| uid != 0) else {
            continue;
        };
        let Some(index) =
            team_objects_at(session, owner, uid).ok().and_then(|teams| teams.iter().position(|&other| other == team))
        else {
            continue;
        };
        if !linked.iter().any(|&(_, seen, _, seen_index)| seen == owner && seen_index == index) {
            linked.push((team, owner, uid, index));
        }
    }
    linked
}
