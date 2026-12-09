//! 从人类经理控制的球队读取球员；同一名球员出现在多支球队名单里时报错。

use std::collections::HashSet;

use fmlibre_core::Session;

use crate::players::{Player, read_player};
use crate::teams::managed_teams;
use crate::upstream::PointerList;

/// 人类经理控制的所有球队里的所有球员，包括关联球队（例如 B 队）。
///
/// 只沿游戏自己的指针读取：球队 → 球队名单 → 球员对象。
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String> {
    let mut roster = Vec::new();
    let mut uids = HashSet::new();
    for object in human_team_objects(session)? {
        let Some(player) = read_player(session, object)? else {
            continue;
        };
        if !uids.insert(player.uid) {
            return Err(format!("player {} appears more than once", player.uid));
        }
        roster.push(player);
    }
    if roster.is_empty() {
        return Err("the human manager's teams have no readable players".to_owned());
    }
    Ok(roster)
}

/// 收集人类经理控制的所有球队的球员对象，包括关联球队；同一名球员出现在多支球队名单里时报错。
pub(crate) fn human_team_objects(session: &Session) -> Result<Vec<u64>, String> {
    let mut seen = HashSet::new();
    let mut objects = Vec::new();
    for team in managed_teams(session)? {
        let list = PointerList::read(&session.process, team.address + session.layout.team.players)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| {
                format!(
                    "team {:#x}: its players list is not a valid list",
                    team.address
                )
            })?;
        for object in list
            .elements(&session.process)
            .map_err(|error| error.to_string())?
        {
            if !seen.insert(object) {
                return Err(format!(
                    "player object {object:#x} appears in more than one team (again in team {:#x})",
                    team.address
                ));
            }
            objects.push(object);
        }
    }
    Ok(objects)
}
