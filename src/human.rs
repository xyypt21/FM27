//! 从训练经理的 keeper 列表读取人类经理控制的所有俱乐部，再沿关联球队补上 B 队所属的俱乐部。
//!
//! 入口是 [`managed_clubs`]。一个俱乐部可以有多支球队（第一队、青年队、二队），所以这里只回答
//! “控制哪些俱乐部”；球队和球队 UID 的读取在 [`crate::teams`]，球员读取在 `squad`。
//! 全程只沿游戏自己的指针走，不扫描俱乐部总表。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::read_u64;
use crate::teams::linked_team_objects;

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
/// 范围是训练经理 keeper 列表里直接记录的俱乐部，加上这些俱乐部运营的关联球队（例如 B 队）
/// 所属的俱乐部。俱乐部自己的球队由 [`crate::teams::managed_teams`] 展开。
pub fn managed_clubs(session: &Session) -> Result<Vec<Club>, String> {
    let mut clubs = keeper_clubs(session)?;
    for club in clubs.clone() {
        for team in linked_team_objects(session, &club)? {
            push_new(&mut clubs, team.club)?;
        }
    }
    Ok(clubs)
}

/// 加入俱乐部；地址已经出现过就报错，不静默去重。
fn push_new(clubs: &mut Vec<Club>, club: Club) -> Result<(), String> {
    if clubs.iter().any(|seen| seen.address == club.address) {
        return Err(format!("club {:#x} appears more than once", club.address));
    }
    clubs.push(club);
    Ok(())
}

/// 只读取训练经理 keeper 列表里直接记录的俱乐部，不含关联球队所属的俱乐部。
fn keeper_clubs(session: &Session) -> Result<Vec<Club>, String> {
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
    let end = read_u64(process, manager + familiarity.managers + 8)?;
    if end < begin || (end - begin) % 8 != 0 {
        return Err(format!(
            "the training manager's keeper list spans {begin:#x}..{end:#x}"
        ));
    }

    let mut clubs: Vec<Club> = Vec::new();
    for at in (begin..end).step_by(8) {
        let keeper = read_u64(process, at)?;
        let address = read_u64(process, keeper + familiarity.club)?;
        let club = read_club(session, address)?;
        push_new(&mut clubs, club)?;
    }

    if clubs.is_empty() {
        return Err("the training manager's keeper list is empty".to_owned());
    }
    Ok(clubs)
}

/// 按对象地址读取俱乐部：先确认类名。
pub(crate) fn read_club(session: &Session, address: u64) -> Result<Club, String> {
    let process = &session.process;
    let club_class = mangled(CLUB_CLASS);
    if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
        return Err(format!("the club at {address:#x} is not a club"));
    }
    Ok(Club { address })
}
