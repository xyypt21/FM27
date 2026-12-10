//! 人类经理控制的所有球队和球员。
//!
//! 入口是 [`managed_teams`] 和 [`human_team_players`]。俱乐部由 [`crate::club`] 找到；
//! 球队列表、关联球队和球队 UID 的底层读取由 [`crate::teams`] 提供。

use fmlibre_core::Session;

use crate::club::keeper_club;
use crate::duplicate;
use crate::players::{Player, read_player};
use crate::teams::{Team, linked_teams, read_team, team_addresses};
use crate::upstream::PointerList;

/// 人类经理控制的所有球队：主控俱乐部自己的球队，加上俱乐部关联球队列表里的球队。
/// 同一支球队出现两次时报错。
pub fn managed_teams(session: &Session) -> Result<Vec<Team>, String> {
    let club = keeper_club(session)?;
    let mut addresses = team_addresses(session, club.address, session.layout.club.teams)?;
    addresses.extend(linked_teams(session, club.address)?);
    duplicate(&addresses)?;
    addresses
        .into_iter()
        .map(|address| read_team(session, address))
        .collect()
}

/// 人类经理控制的所有球队里的所有球员。
///
/// 只沿游戏自己的指针读取：球队 → 球队名单 → 球员对象。同一名球员出现在多支球队名单里时
/// 报错。
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String> {
    let mut roster = Vec::new();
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
            if let Some(player) = read_player(session, object)? {
                roster.push(player);
            }
        }
    }
    let uids: Vec<u64> = roster.iter().map(|player| u64::from(player.uid)).collect();
    duplicate(&uids)?;
    Ok(roster)
}
