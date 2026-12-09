//! 从训练经理的列表读取人类经理执教的俱乐部，再沿关联球队补上青年队、二队等俱乐部。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session, read_fm_string};

use crate::upstream::PointerList;
use crate::{read_u32, read_u64};

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 球队 UID。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的偏移；第一队和
/// 二队通常与俱乐部 UID 相同，青年队可以有独立 UID。
const TEAM_UID: u64 = 0x0C;

/// 球队名称的 FM string 指针。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的
/// 偏移；第一队这里是空指针，仍然使用俱乐部名。读不出时回退到俱乐部简称加球队类型。
const TEAM_NAME: u64 = 0x18;

/// 人类经理执教的俱乐部：UID、名字和对象地址。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Club {
    pub uid: u32,
    /// 游戏语言里的俱乐部全名。
    pub name: String,
    /// 游戏语言里的俱乐部简称；没有简称时为 `None`。
    pub short_name: Option<String>,
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 人类经理控制的一支球队；`uid` 是球队自己的 UID，俱乐部 UID 在 `club_uid`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub uid: u32,
    pub club_uid: u32,
    pub name: String,
}

/// 按对象地址读取俱乐部：先确认类名，再读 UID 和名字。
fn read_club(session: &Session, address: u64) -> Result<Club, String> {
    let process = &session.process;
    let club_class = mangled(CLUB_CLASS);
    if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
        return Err(format!("the club at {address:#x} is not a club"));
    }
    let uid = read_u32(process, address + session.layout.club.uid)?;
    let name_ptr = read_u64(process, address + session.layout.club.name)?;
    let name = read_fm_string(process, name_ptr)
        .ok_or_else(|| format!("club {uid}: could not read its name"))?;
    let short_name_ptr = read_u64(process, address + session.layout.club.short_name)?;
    let short_name = read_fm_string(process, short_name_ptr);
    Ok(Club {
        uid,
        name,
        short_name,
        address,
    })
}

/// 从训练经理的经理列表读取人类经理执教的所有俱乐部，包括青年队和二队。
pub fn human_clubs(session: &Session) -> Result<Vec<Club>, String> {
    let mut clubs = human_keeper_clubs(session)?;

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

/// 人类经理控制的所有球队，包括青年队和二队；每支球队都有自己的 UID。
pub fn human_teams(session: &Session) -> Result<Vec<Team>, String> {
    let mut teams = Vec::new();
    for club in human_clubs(session)? {
        for address in club_teams(session, &club)? {
            let t = &session.layout.team;
            let kind = read_u8(&session.process, address + t.kind)?;
            let age_limit = read_u8(&session.process, address + t.age_limit)?;
            let uid = read_u32(&session.process, address + TEAM_UID)?;
            let name = if kind == 0 {
                club.name.clone()
            } else {
                read_u64(&session.process, address + TEAM_NAME)
                    .ok()
                    .and_then(|ptr| read_fm_string(&session.process, ptr))
                    .unwrap_or_else(|| {
                        let base = club.short_name.as_deref().unwrap_or(&club.name);
                        if age_limit < 100 {
                            format!("{base} U{age_limit}")
                        } else {
                            format!("{base} kind {kind}")
                        }
                    })
            };
            teams.push(Team {
                uid,
                club_uid: club.uid,
                name,
            });
        }
    }
    if teams.is_empty() {
        return Err("the human manager's clubs have no teams".to_owned());
    }
    Ok(teams)
}

/// 读取 1 字节；球队类型和年龄上限都是 `u8`。
fn read_u8(process: &fmlibre_mem::Process, at: u64) -> Result<u8, String> {
    let bytes = process
        .read_bytes(at, 1)
        .map_err(|error| format!("could not read {at:#x}: {error}"))?;
    Ok(bytes[0])
}

/// 只读取训练经理 keeper 列表里直接记录的俱乐部，不含关联俱乐部。
pub(crate) fn human_keeper_clubs(session: &Session) -> Result<Vec<Club>, String> {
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

/// 读取位于 `club` 的俱乐部的球队；每支球队都必须指回该俱乐部。
pub(crate) fn club_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let list = PointerList::read(process, club.address + c.teams)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("club {}: its teams list is not a valid list", club.uid))?;
    let teams = list.elements(process).map_err(|error| error.to_string())?;
    for &team in &teams {
        let owner = read_u64(process, team + t.club)?;
        if owner != club.address {
            return Err(format!(
                "club {}: team {team:#x} belongs to another club",
                club.uid
            ));
        }
    }
    Ok(teams)
}

/// 读取俱乐部运营的其他俱乐部的高级球队（例如 B 队）：所属俱乐部、它在对方球队列表
/// 里的下标、球队地址。
///
/// 只保留两项都成立的条目：球队指向另一个俱乐部，且球队出现在那个俱乐部自己的
/// 球队列表里。列表里混入的自身球队、失效指针或重复项会跳过。
fn linked_entries(session: &Session, club: &Club) -> Result<Vec<(Club, usize, u64)>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Ok(Vec::new());
    };
    let list = PointerList::read_or_empty(process, club.address + offset)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            format!(
                "club {}: its linked teams list is not a valid list",
                club.uid
            )
        })?;
    let mut linked = Vec::new();
    let mut seen: Vec<(u64, usize)> = Vec::new();
    for team in list.elements(process).map_err(|error| error.to_string())? {
        let Ok(owner_address) = read_u64(process, team + t.club) else {
            continue;
        };
        if owner_address == club.address {
            continue;
        }
        let Ok(owner) = read_club(session, owner_address) else {
            continue;
        };
        let Ok(owner_teams) = club_teams(session, &owner) else {
            continue;
        };
        let Some(index) = owner_teams.iter().position(|&other| other == team) else {
            continue;
        };
        if seen
            .iter()
            .any(|&(seen_owner, seen_index)| seen_owner == owner.address && seen_index == index)
        {
            continue;
        }
        seen.push((owner.address, index));
        linked.push((owner, index, team));
    }
    Ok(linked)
}

/// 读取俱乐部运营的其他俱乐部的高级球队（例如 B 队）地址。
pub(crate) fn linked_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String> {
    Ok(linked_entries(session, club)?
        .into_iter()
        .map(|(_, _, team)| team)
        .collect())
}

/// 读取俱乐部运营的其他俱乐部本身，按俱乐部地址去重。
fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String> {
    let mut clubs: Vec<Club> = Vec::new();
    for (owner, _, _) in linked_entries(session, club)? {
        if !clubs.iter().any(|club| club.address == owner.address) {
            clubs.push(owner);
        }
    }
    Ok(clubs)
}
