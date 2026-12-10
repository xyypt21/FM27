//! 球队相关读取：球队类型、俱乐部的球队列表、关联球队，以及球队自己的 UID。
//!
//! 人类经理最终控制哪些球队由 [`crate::human::managed_teams`] 决定；这里只提供球队和
//! 俱乐部指针列表的底层读取，不扫描总表。

use fmlibre_core::Session;
use fmlibre_core::rtti::{class_of, mangled};

use crate::upstream::PointerList;
use crate::{read_u32, read_u64};

/// 球队对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const TEAM_CLASS: &str = "db::TEAM";

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 球队 UID。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的偏移；每支球队
/// 都从同一个字段读自己的 UID，不依赖也不保证等于所属俱乐部的 UID。
const TEAM_UID: u64 = 0x0C;

/// 一支球队，对应 `db::TEAM`。
///
/// `uid` 是本项目为 `human-club` 额外读取的字段，上游 `TeamLayout` 里没有。球队属于哪个
/// 俱乐部由调用方在读取时确定，不再存进 `Team`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub uid: u32,
    /// 球队对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 从球队对象地址读取 UID，组装成 [`Team`]。
pub(crate) fn read_team(session: &Session, address: u64) -> Result<Team, String> {
    Ok(Team {
        uid: read_u32(&session.process, address + TEAM_UID)?,
        address,
    })
}

/// 俱乐部运营的关联球队所属的俱乐部，按发现顺序返回。
///
/// 关联球队列表只是一个指针列表，可能包含失效对象；没有关联球队时返回空列表。列表里的
/// 对象已经由 [`team_addresses`] 确认是 `db::TEAM`，这里再读它指向的俱乐部并确认是
/// `db::CLUB`。如果某个关联球队指回当前俱乐部，结果里会保留它，由调用方统一检测重复。
pub(crate) fn linked_clubs(session: &Session, club: u64) -> Result<Vec<u64>, String> {
    let Some(offset) = session.layout.club.linked_teams else {
        return Ok(Vec::new());
    };
    let (process, t) = (&session.process, &session.layout.team);
    let mut clubs: Vec<u64> = Vec::new();
    for team in team_addresses(session, club, offset)? {
        let Ok(owner) = read_u64(process, team + t.club) else {
            continue;
        };
        check_club(session, owner)?;
        clubs.push(owner);
    }
    Ok(clubs)
}

/// 确认地址上的对象是 `db::CLUB`。
pub(crate) fn check_club(session: &Session, address: u64) -> Result<(), String> {
    let club_class = mangled(CLUB_CLASS);
    if class_of(&session.process, &session.plugin, address).as_deref() != Some(club_class.as_str())
    {
        return Err(format!("the club at {address:#x} is not a club"));
    }
    Ok(())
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
