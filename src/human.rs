//! 从训练经理的 keeper 列表读取人类经理执教的俱乐部，再沿关联球队补上青年队、二队等俱乐部。
//!
//! 这里只负责“哪些俱乐部归人类经理控制”；球队和球队 UID 的读取在 [`crate::teams`]。
//! 全程只沿游戏自己的指针走，不扫描俱乐部总表。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::teams::linked_team_objects;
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

/// 人类经理控制的所有俱乐部，包括青年队、二队等关联俱乐部，按俱乐部地址去重。
pub fn managed_clubs(session: &Session) -> Result<Vec<GameObject>, String> {
    let mut clubs = keeper_clubs(session)?;

    // 主俱乐部之外，俱乐部运营的关联球队（例如青年队、二队）也属于人类经理控制的范围。
    let mut next = 0;
    while next < clubs.len() {
        let club = clubs[next].clone();
        next += 1;
        for linked in linked_clubs(session, &club)? {
            if !clubs.iter().any(|club| club.address == linked.address) {
                clubs.push(linked);
            }
        }
    }

    Ok(clubs)
}

/// 只读取训练经理 keeper 列表里直接记录的俱乐部，不含关联俱乐部。
pub(crate) fn keeper_clubs(session: &Session) -> Result<Vec<GameObject>, String> {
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
        if clubs.iter().any(|seen| seen.address == club.address) {
            continue;
        }
        clubs.push(club);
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

/// 读取俱乐部运营的其他俱乐部本身，按俱乐部地址去重。
fn linked_clubs(session: &Session, club: &GameObject) -> Result<Vec<GameObject>, String> {
    let (process, t) = (&session.process, &session.layout.team);
    let mut clubs: Vec<GameObject> = Vec::new();
    for team in linked_team_objects(session, club)? {
        let Ok(owner_address) = read_u64(process, team.address + t.club) else {
            continue;
        };
        let Ok(owner) = read_club(session, owner_address) else {
            continue;
        };
        if !clubs.iter().any(|club| club.address == owner.address) {
            clubs.push(owner);
        }
    }
    Ok(clubs)
}
