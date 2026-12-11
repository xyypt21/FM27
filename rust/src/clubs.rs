//! 俱乐部和球队的定向读取。
//!
//! 从训练经理的 keeper 列表找到人类经理控制的俱乐部，再读俱乐部的球队列表和关联球队。
//! 这里只返回对象地址，不扫描俱乐部总表；球队和球员的展开在 [`crate::human`]。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::session::read_u64;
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

/// 一支球队，对应 `db::TEAM`。只保存对象地址，所属俱乐部由调用方在读取时确定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Team {
    /// 球队对象地址；只在本次进程内有效。
    pub(crate) address: u64,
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
