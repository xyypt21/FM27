//! 球队相关读取：俱乐部自己的球队和关联球队，以及球队自己的 UID 和所属俱乐部。
//!
//! 人类经理控制哪些俱乐部由 [`crate::human::managed_clubs`] 决定；这里再展开每个俱乐部的
//! 球队。俱乐部是 [`crate::human::Club`]，球队是本文件的 [`Team`]，两种对象分开表示。
//! 球队用所属俱乐部和它在俱乐部列表里的位置说明归属，和上游的读法一致。

use fmlibre_core::Session;

use crate::human::{Club, managed_clubs};
use crate::upstream::PointerList;
use crate::{duplicate, read_u32, read_u64};

/// 球队 UID。上游 `TeamLayout` 没有放置它，这是当前 build 实机确认的偏移；每支球队
/// 都从同一个字段读自己的 UID，不依赖也不保证等于所属俱乐部的 UID。
const TEAM_UID: u64 = 0x0C;

/// 一支球队，对应 `db::TEAM`；属于某个俱乐部。
///
/// `club` 和 `index` 一起说明它是哪个俱乐部的哪一支，对应上游“俱乐部 UID + 球队下标”的
/// 标识方式。`uid` 是本项目为 `human-club` 额外读取的字段，上游 `TeamLayout` 里没有。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub uid: u32,
    /// 球队对象地址；只在本次进程内有效。
    pub address: u64,
    /// 所属俱乐部。
    pub club: Club,
    /// 在所属俱乐部 `teams` 列表里的位置，0 是第一队。
    pub index: usize,
}

/// 人类经理控制的所有俱乐部下面的所有球队，包括第一队、青年队和二队。
/// 同一支球队出现两次时报错。
pub(crate) fn managed_teams(session: &Session) -> Result<Vec<Team>, String> {
    let mut teams: Vec<Team> = Vec::new();
    for club in managed_clubs(session)? {
        teams.extend(club_team_objects(session, &club)?);
    }
    let addresses: Vec<u64> = teams.iter().map(|team| team.address).collect();
    if let Some(address) = duplicate(&addresses) {
        return Err(format!("team {address:#x} appears more than once"));
    }

    if teams.is_empty() {
        return Err("the human manager's clubs have no teams".to_owned());
    }
    Ok(teams)
}

/// 人类经理控制的所有球队 UID，包括青年队、二队等球队；每支球队都有自己的 UID。
pub fn managed_team_uids(session: &Session) -> Result<Vec<u32>, String> {
    Ok(managed_teams(session)?
        .into_iter()
        .map(|team| team.uid)
        .collect())
}

/// 按对象地址读取一支球队：UID 在 `TEAM_UID`，归属由调用方传入的俱乐部和下标确定。
fn read_team(session: &Session, address: u64, club: Club, index: usize) -> Result<Team, String> {
    let uid = read_u32(&session.process, address + TEAM_UID)?;
    Ok(Team {
        uid,
        address,
        club,
        index,
    })
}

/// 读取属于 `club` 自己的球队；每支球队都必须指回该俱乐部。
pub(crate) fn club_team_objects(session: &Session, club: &Club) -> Result<Vec<Team>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let list = PointerList::read(process, club.address + c.teams)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            format!(
                "club {:#x}: its teams list is not a valid list",
                club.address
            )
        })?;
    let mut teams = Vec::new();
    for (index, team) in list
        .elements(process)
        .map_err(|error| error.to_string())?
        .into_iter()
        .enumerate()
    {
        let owner = read_u64(process, team + t.club)?;
        if owner != club.address {
            return Err(format!(
                "club {:#x}: team {team:#x} belongs to another club",
                club.address
            ));
        }
        teams.push(read_team(session, team, club.clone(), index)?);
    }
    let addresses: Vec<u64> = teams.iter().map(|team| team.address).collect();
    if let Some(address) = duplicate(&addresses) {
        return Err(format!(
            "club {:#x}: team {address:#x} is listed twice",
            club.address
        ));
    }
    Ok(teams)
}

/// 读取俱乐部运营的其他俱乐部的球队（例如 B 队）。
///
/// 只保留两项都成立的条目：球队指向另一个俱乐部，且球队出现在那个俱乐部自己的球队
/// 列表里。列表里混入的自身球队或失效指针会跳过；同一支球队出现两次则报错。
pub(crate) fn linked_team_objects(session: &Session, club: &Club) -> Result<Vec<Team>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let Some(offset) = c.linked_teams else {
        return Ok(Vec::new());
    };
    let list = PointerList::read_or_empty(process, club.address + offset)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| {
            format!(
                "club {:#x}: its linked teams list is not a valid list",
                club.address
            )
        })?;
    let mut linked: Vec<Team> = Vec::new();
    for team in list.elements(process).map_err(|error| error.to_string())? {
        let Ok(owner_address) = read_u64(process, team + t.club) else {
            continue;
        };
        if owner_address == club.address {
            continue;
        }
        let owner = Club {
            address: owner_address,
        };
        let Ok(owner_teams) = club_team_objects(session, &owner) else {
            continue;
        };
        let Some(team) = owner_teams.into_iter().find(|other| other.address == team) else {
            continue;
        };
        linked.push(team);
    }
    let addresses: Vec<u64> = linked.iter().map(|team| team.address).collect();
    if let Some(address) = duplicate(&addresses) {
        return Err(format!(
            "club {:#x}: team {address:#x} is listed twice",
            club.address
        ));
    }
    Ok(linked)
}

/// 俱乐部运营的关联球队所属的俱乐部，按发现顺序返回。
///
/// 关联球队本身仍由 [`linked_team_objects`] 校验；这里只把每支球队的 `club` 取出来，
/// 让调用方看到的仍然是“俱乐部 → 关联俱乐部”，不需要处理球队。
pub(crate) fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String> {
    Ok(linked_team_objects(session, club)?
        .into_iter()
        .map(|team| team.club)
        .collect())
}
