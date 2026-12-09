//! 从俱乐部自己的球队列表和关联球队列表读取球员；同一名球员出现在多支球队名单里时报错。

use std::collections::HashSet;

use fmlibre_core::Session;

use crate::human::keeper_clubs;
use crate::players::{Player, is_virtual_player, read_player};
use crate::teams::{club_team_objects, linked_team_objects};
use crate::upstream::PointerList;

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
    for club in keeper_clubs(session)? {
        let mut teams: Vec<u64> = club_team_objects(session, &club)?
            .into_iter()
            .map(|team| team.address)
            .collect();
        teams.extend(
            linked_team_objects(session, &club)?
                .into_iter()
                .map(|team| team.address),
        );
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
                if is_virtual_player(session, object) {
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
