//! 从训练经理的 keeper 列表读取人类经理控制的所有球队，包括第一队、青年队和二队。
//!
//! 入口是 [`managed_teams`]：先读每个 keeper 指向的俱乐部，再取俱乐部自己的球队和它运营的
//! 关联球队。球队所属俱乐部和球队 UID 的解析在 [`crate::teams`]；球员读取在 `squad`。
//! 全程只沿游戏自己的指针走，不扫描俱乐部总表。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::teams::{club_team_objects, linked_team_objects};
use crate::{read_u32, read_u64};

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 游戏里的一个对象：UID 和对象地址。俱乐部和球队都用它表示，UID 的读取偏移不同。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameObject {
    pub uid: u32,
    /// 对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 人类经理控制的所有球队，按球队地址去重。
///
/// 范围是训练经理 keeper 列表里每个俱乐部自己的球队，加上这些俱乐部运营的关联球队
/// （例如 B 队）。不是“关联俱乐部名下的所有球队”。
pub fn managed_teams(session: &Session) -> Result<Vec<GameObject>, String> {
    let mut teams: Vec<GameObject> = Vec::new();
    for club in keeper_clubs(session)? {
        for team in club_team_objects(session, &club)? {
            push_unique(&mut teams, team);
        }
        for team in linked_team_objects(session, &club)? {
            push_unique(&mut teams, team);
        }
    }

    if teams.is_empty() {
        return Err("the human manager's clubs have no teams".to_owned());
    }
    Ok(teams)
}

/// 按地址去重后加入球队列表。
fn push_unique(teams: &mut Vec<GameObject>, team: GameObject) {
    if !teams.iter().any(|seen| seen.address == team.address) {
        teams.push(team);
    }
}

/// 只读取训练经理 keeper 列表里直接记录的俱乐部，不含关联俱乐部。
fn keeper_clubs(session: &Session) -> Result<Vec<GameObject>, String> {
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

    let mut clubs: Vec<GameObject> = Vec::new();
    for at in (begin..end).step_by(8) {
        let keeper = read_u64(process, at)?;
        let address = read_u64(process, keeper + familiarity.club)?;
        let club = read_club(session, address)?;
        if !clubs.iter().any(|seen| seen.address == club.address) {
            clubs.push(club);
        }
    }

    if clubs.is_empty() {
        return Err("the training manager's keeper list is empty".to_owned());
    }
    Ok(clubs)
}

/// 按对象地址读取俱乐部：先确认类名，再读 UID。
pub(crate) fn read_club(session: &Session, address: u64) -> Result<GameObject, String> {
    let process = &session.process;
    let club_class = mangled(CLUB_CLASS);
    if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
        return Err(format!("the club at {address:#x} is not a club"));
    }
    let uid = read_u32(process, address + session.layout.club.uid)?;
    Ok(GameObject { uid, address })
}
