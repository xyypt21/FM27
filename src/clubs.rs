//! 俱乐部对象，以及俱乐部之间的关系：关联球队所属的俱乐部。
//!
//! 人类经理控制哪些俱乐部由 [`crate::human::managed_clubs`] 决定；这里只提供 [`Club`]
//! 和从关联球队反查俱乐部的 [`linked_clubs`]。球队本身的读取在 [`crate::teams`]。

use fmlibre_core::Session;

use crate::read_u64;
use crate::teams::team_addresses;

/// 俱乐部：游戏里的组织对象，对应 `db::CLUB`。
///
/// 俱乐部没有球员列表；球员挂在它下面的球队上，见 [`crate::teams::Team`]。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Club {
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 俱乐部运营的关联球队所属的俱乐部，按发现顺序返回。
///
/// 关联球队列表只是一个指针列表，可能包含当前俱乐部自己的球队或失效对象；没有关联球队时
/// 返回空列表。列表里的对象已经由 [`team_addresses`] 确认是 `db::TEAM`，这里只读它指向的
/// 俱乐部。
pub(crate) fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Ok(Vec::new());
    };
    let mut clubs: Vec<Club> = Vec::new();
    for team in team_addresses(session, club, offset)? {
        let Ok(owner_address) = read_u64(process, team + t.club) else {
            continue;
        };
        if owner_address == club.address {
            continue;
        }
        clubs.push(Club {
            address: owner_address,
        });
    }
    Ok(clubs)
}
