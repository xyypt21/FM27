//! 人类经理控制的所有球队和球员。
//!
//! 入口是 [`managed_teams`] 和 [`human_team_players`]：前者从主控俱乐部出发，合并俱乐部
//! 自己的球队和关联球队；后者再遍历这些球队读球员。
//! 俱乐部由 [`crate::clubs`] 找到，球员字段由 [`crate::players`] 读取。

use fmlibre_core::Session;

use crate::clubs::{Team, keeper_club, linked_teams, team_addresses};
use crate::players::{Player, read_player};
use crate::upstream::PointerList;

/// 人类经理控制的所有球队：主控俱乐部自己的球队，加上俱乐部关联球队列表里的球队。
/// 同一支球队出现两次时报错。
pub(crate) fn managed_teams(session: &Session) -> Result<Vec<Team>, String> {
    let club = keeper_club(session)?;
    let mut addresses = team_addresses(session, club.address, session.layout.club.teams)?;
    addresses.extend(linked_teams(session, club.address)?);
    duplicate(&addresses)?;
    Ok(addresses
        .into_iter()
        .map(|address| Team { address })
        .collect())
}

/// 人类经理控制的所有球队里的所有球员。
///
/// 只沿游戏自己的指针读取：球队 → 球队名单 → 球员对象。同一名球员出现在多支球队名单里时
/// 报错。
pub(crate) fn human_team_players(session: &Session) -> Result<Vec<Player>, String> {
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

/// 检查列表：空列表和重复值都报错。
///
/// 只接收 `u64`，俱乐部地址、球队地址和球员 UID 都可以先转成 `u64` 再传入。调用方先把
/// 条目收集完，最后调用一次。
pub(crate) fn duplicate(values: &[u64]) -> Result<(), String> {
    if values.is_empty() {
        return Err("the list is empty".to_owned());
    }
    for (index, value) in values.iter().enumerate() {
        if values[..index].contains(value) {
            return Err(format!("{value:#x} appears more than once"));
        }
    }
    Ok(())
}
