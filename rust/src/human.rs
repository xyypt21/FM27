//! 人类经理控制的俱乐部、球队和球员。
//!
//! 从训练经理的 keeper 列表找到主控俱乐部，再合并俱乐部自己的球队和关联球队。
//! [`human_team_players`] 遍历这些球队的名单读球员。
//! 这里只返回对象地址，不扫描俱乐部总表；球员字段由 [`crate::players`] 读取。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::ability::read_u64;
use crate::players::{Player, read_player};
use crate::upstream::PointerList;

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 球队对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const TEAM_CLASS: &str = "db::TEAM";

/// 俱乐部：游戏里的组织对象，对应 `db::CLUB`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Club {
    /// 俱乐部对象地址；只在本次进程内有效。
    pub(crate) address: u64,
}

/// 一支球队，对应 `db::TEAM`。只保存对象地址，所属俱乐部由调用方在读取时确定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Team {
    /// 球队对象地址；只在本次进程内有效。
    pub(crate) address: u64,
}

/// 训练经理 keeper 列表里第一个 keeper 记录的俱乐部。
pub(crate) fn keeper_club(session: &Session) -> Result<Club, String> {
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

    let club_class = mangled(CLUB_CLASS);
    if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
        return Err(format!("the club at {address:#x} is not a club"));
    }
    Ok(Club { address })
}

/// 读俱乐部对象里的关联球队列表，例如 B 队。
///
/// 关联球队本身就是 `db::TEAM`，这里直接返回球队地址，不再转换成所属俱乐部。
/// `linked_teams` 没有放置时返回空列表；列表头全零时也按空列表处理。
pub(crate) fn linked_teams(session: &Session, club: u64) -> Result<Vec<u64>, String> {
    let Some(offset) = session.layout.club.linked_teams else {
        return Ok(Vec::new());
    };
    team_addresses(session, club, offset)
}

/// 读 `club` 在 `offset` 处的球队指针列表，并确认每一项都是 `db::TEAM`。
/// 头部全零时按空列表处理。
pub(crate) fn team_addresses(
    session: &Session,
    club: u64,
    offset: u64,
) -> Result<Vec<u64>, String> {
    let process = &session.process;
    let teams = PointerList::read_or_empty(process, club + offset)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("club {club:#x}: its team list is not a valid list"))?
        .elements(process)
        .map_err(|error| error.to_string())?;
    let team_class = mangled(TEAM_CLASS);
    for &team in &teams {
        if class_of(process, &session.plugin, team).as_deref() != Some(team_class.as_str()) {
            return Err(format!("the team at {team:#x} is not a team"));
        }
    }
    Ok(teams)
}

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
