//! 从训练经理找到主控俱乐部，再展开它和关联球队所属俱乐部的全部球队。
//!
//! 入口是 [`managed_teams`]。俱乐部和球队都是 [`crate::teams`] 里的对象；这里只负责
//! 决定“人类经理控制哪些俱乐部”，球队列表、关联球队和球队 UID 的读取由 `teams` 提供。

use fmlibre_core::{Manager, Session};

use crate::teams::{Team, check_club, linked_clubs, read_team, team_addresses};
use crate::{duplicate, read_u64};

/// 人类经理控制的所有球队，包括主控俱乐部的第一队、青年队，以及关联球队所属俱乐部的
/// 全部球队。同一支球队出现两次时报错。
pub fn managed_teams(session: &Session) -> Result<Vec<Team>, String> {
    let club = keeper_club(session)?;
    let mut clubs = vec![club];
    clubs.extend(linked_clubs(session, club)?);
    duplicate(&clubs)?;

    let mut teams = Vec::new();
    for club in clubs {
        for address in team_addresses(session, club, session.layout.club.teams)? {
            teams.push(read_team(session, address)?);
        }
    }
    let addresses: Vec<u64> = teams.iter().map(|team| team.address).collect();
    duplicate(&addresses)?;
    Ok(teams)
}

/// 只读训练经理 keeper 列表里的第一个俱乐部，不含关联球队。
fn keeper_club(session: &Session) -> Result<u64, String> {
    let familiarity = session
        .layout
        .familiarity
        .as_ref()
        .ok_or("this build does not place the training manager")?;
    let place = session
        .manager_place(Manager::Training)
        .ok_or("the training manager was not found")?;
    let process = &session.process;

    let manager = read_u64(process, session.plugin.base + place.rva)?;
    let begin = read_u64(process, manager + familiarity.managers)?;

    let keeper = read_u64(process, begin)?;
    let address = read_u64(process, keeper + familiarity.club)?;
    check_club(session, address)?;
    Ok(address)
}
