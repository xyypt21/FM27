//! 从俱乐部自己的球队列表和关联球队列表读取球员；同一名球员出现在多支球队名单里时报错。

use std::collections::HashSet;

use fmlibre_core::Session;
use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_mem::is_user_pointer;

use crate::human::{Club, human_clubs};
use crate::players::{Player, read_player};
use crate::upstream::PointerList;
use crate::{read_u32, read_u64};

/// 虚拟球员（灰人）的类名；关联球队名单里可能出现，但没有真实能力字段。
const VIRTUAL_PLAYER_CLASS: &str = "db::VIRTUAL_PLAYER";

/// 人类经理执教俱乐部的所有球队里的所有球员，包括关联球队（例如 B 队）。
///
/// 只沿游戏自己的指针读取：人类俱乐部 → 俱乐部的球队列表 → 关联球队列表 → 每支球队 → 球队名单。
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String> {
    let mut roster = Vec::new();
    for object in human_team_objects(session)? {
        roster.push(read_player(session, object)?);
    }
    if roster.is_empty() {
        return Err("the human manager's teams have no readable players".to_owned());
    }
    Ok(roster)
}

/// 收集人类经理执教的所有球队的球员对象，包括关联球队；同一名球员出现在多支球队名单里时报错。
pub(crate) fn human_team_objects(session: &Session) -> Result<Vec<u64>, String> {
    let mut seen = HashSet::new();
    let mut objects = Vec::new();
    let virtual_player = mangled(VIRTUAL_PLAYER_CLASS);
    for club in human_clubs(session)? {
        let mut teams = club_teams(session, &club)?;
        teams.extend(linked_teams(session, &club)?);
        teams.sort_unstable();
        teams.dedup();
        for team in teams {
            let list = PointerList::read(&session.process, team + session.layout.team.players)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("team {team:#x}: its players list is not a valid list"))?;
            for object in list
                .elements(&session.process)
                .map_err(|error| error.to_string())?
            {
                if class_of(&session.process, &session.plugin, object).as_deref()
                    == Some(virtual_player.as_str())
                {
                    continue;
                }
                if !seen.insert(object) {
                    return Err(format!(
                        "player object {object:#x} appears in more than one team (again in team {team:#x})"
                    ));
                }
                objects.push(object);
            }
        }
    }
    Ok(objects)
}

/// 读取位于 `club` 的俱乐部的球队；每支球队都必须指回该俱乐部。
fn club_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let list = PointerList::read(process, club.address + c.teams)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("club {}: its teams list is not a valid list", club.uid))?;
    let teams = list.elements(process).map_err(|error| error.to_string())?;
    for &team in &teams {
        let owner = read_u64(process, team + t.club)?;
        if owner != club.address {
            return Err(format!(
                "club {}: team {team:#x} belongs to another club",
                club.uid
            ));
        }
    }
    Ok(teams)
}

/// 读取俱乐部运营的其他俱乐部的高级球队（例如 B 队）地址。
///
/// 只保留三项都成立的条目：球队指向另一个俱乐部，该俱乐部有 UID，且球队出现在那个
/// 俱乐部自己的球队列表里。列表里混入的自身球队、失效指针或重复项会跳过。
fn linked_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String> {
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
    let mut seen: Vec<(u64, usize)> = Vec::new();
    for team in list.elements(process).map_err(|error| error.to_string())? {
        if !is_user_pointer(team) {
            continue;
        }
        let Ok(owner) = read_u64(process, team + t.club) else {
            continue;
        };
        if !is_user_pointer(owner) || owner == club.address {
            continue;
        }
        let Ok(uid) = read_u32(process, owner + c.uid) else {
            continue;
        };
        if uid == 0 {
            continue;
        }
        let Ok(owner_teams) = club_teams(
            session,
            &Club {
                uid,
                address: owner,
            },
        ) else {
            continue;
        };
        let Some(index) = owner_teams.iter().position(|&other| other == team) else {
            continue;
        };
        if seen
            .iter()
            .any(|&(seen_owner, seen_index)| seen_owner == owner && seen_index == index)
        {
            continue;
        }
        seen.push((owner, index));
        linked.push(team);
    }
    Ok(linked)
}
