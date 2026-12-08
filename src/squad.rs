//! 从俱乐部自己的球队列表和球队名单读取球员；同一名球员出现在多支球队名单里时报错。

use std::collections::HashSet;

use fmlibre_core::Session;

use crate::human::{Club, human_clubs};
use crate::players::{Player, read_player};
use crate::read_u64;
use crate::upstream::PointerList;

/// 人类经理执教俱乐部的所有球队里的所有球员。
///
/// 只沿游戏自己的指针读取：人类俱乐部 → 俱乐部的球队列表 → 每支球队 → 球队名单。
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

/// 收集人类经理执教的所有球队的球员对象，同一名球员出现在多支球队名单里时报错。
pub(crate) fn human_team_objects(session: &Session) -> Result<Vec<u64>, String> {
    let mut seen = HashSet::new();
    let mut objects = Vec::new();
    for club in human_clubs(session)? {
        for team in club_teams(session, &club)? {
            let list = PointerList::read(&session.process, team + session.layout.team.players)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("team {team:#x}: its players list is not a valid list"))?;
            for object in list
                .elements(&session.process)
                .map_err(|error| error.to_string())?
            {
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
