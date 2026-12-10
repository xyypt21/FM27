//! 从训练经理的 keeper 列表读取人类经理控制的所有俱乐部，再沿关联球队补上 B 队所属的俱乐部。
//!
//! 入口是 [`managed_clubs`]。一个俱乐部可以有多支球队（第一队、青年队、二队），所以这里只回答
//! “控制哪些俱乐部”；球队和球队 UID 的读取在 [`crate::teams`]，球员读取在 `squad`。
//! 全程只沿游戏自己的指针走，不扫描俱乐部总表。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::teams::team_addresses;
use crate::{duplicate, read_u64};

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 俱乐部：游戏里的组织对象，对应 `db::CLUB`。
///
/// 俱乐部没有球员列表；球员挂在它下面的球队上，见 [`crate::teams::Team`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Club {
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 人类经理控制的所有俱乐部，按发现顺序返回；同一个俱乐部出现两次时报错。
///
/// 范围是训练经理 keeper 列表里第一个 keeper 记录的俱乐部，加上这个俱乐部运营的关联球队
/// （例如 B 队）所属的俱乐部。俱乐部自己的球队由 [`crate::teams::managed_teams`] 展开。
pub fn managed_clubs(session: &Session) -> Result<Vec<Club>, String> {
    let club = keeper_club(session)?;
    let mut clubs = vec![club.clone()];
    clubs.extend(linked_clubs(session, &club)?);
    let addresses: Vec<u64> = clubs.iter().map(|club| club.address).collect();
    duplicate(&addresses)?;
    Ok(clubs)
}

/// 只读训练经理 keeper 列表里的第一个俱乐部，不含关联球队所属的俱乐部。
fn keeper_club(session: &Session) -> Result<Club, String> {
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

/// 俱乐部运营的关联球队所属的俱乐部，按发现顺序返回。
///
/// 关联球队列表只是一个指针列表，可能包含失效对象；没有关联球队时返回空列表。列表里的对象
/// 已经由 [`team_addresses`] 确认是 `db::TEAM`，这里再读它指向的俱乐部并确认是 `db::CLUB`。
/// 如果某个关联球队指回当前俱乐部，结果里会保留它，由 `managed_clubs` 的重复检测报错。
fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Ok(Vec::new());
    };
    let mut clubs: Vec<Club> = Vec::new();
    for team in team_addresses(session, club, offset)? {
        let Ok(owner_address) = read_u64(process, team + t.club) else {
            continue;
        };
        let club_class = mangled(CLUB_CLASS);
        if class_of(process, &session.plugin, owner_address).as_deref() != Some(club_class.as_str())
        {
            return Err(format!("the club at {owner_address:#x} is not a club"));
        }
        clubs.push(Club {
            address: owner_address,
        });
    }
    Ok(clubs)
}
