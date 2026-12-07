//! 从俱乐部自己的球队列表和球队名单读取球员。

use std::collections::HashMap;

use fmlibre_core::{FmDate, Session};
use fmlibre_mem::is_user_pointer;

use crate::human::{Club, human_clubs};
use crate::players::read_player;
use crate::upstream::PointerList;

/// 一个俱乐部最多允许的球队数；俱乐部通常只有几支。
const MOST_TEAMS: u64 = 16;

/// 名单里的一名球员，按显示需要整理好的字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquadPlayer {
    /// 名和姓，都没有时用 `UID <uid>`。
    pub name: String,
    pub uid: u32,
    /// 按游戏当前日期算出的整岁年龄；日期缺失时为 `None`。
    pub age: Option<u16>,
    pub current_ability: u16,
    /// 负数表示潜力是一个范围，按补码重新解释。
    pub potential_ability: i16,
}

/// 人类经理执教俱乐部的第一支球队（高级队）里的所有球员。
///
/// 只沿游戏自己的指针读取：人类俱乐部 → 俱乐部的球队列表 → 第一支球队 → 球队名单。
pub fn human_team_players(session: &Session) -> Result<Vec<SquadPlayer>, String> {
    let today = session.game_date();
    let mut shifts: HashMap<u64, u64> = HashMap::new();
    let mut warn = |message: String| eprintln!("warning: {message}");
    let mut roster = Vec::new();
    for club in human_clubs(session)? {
        let teams = club_teams(session, &club)?;
        let Some(&team) = teams.first() else {
            warn(format!("club {}: it has no teams", club.uid));
            continue;
        };
        roster.extend(team_players(session, team, today, &mut shifts, &mut warn)?);
    }
    if roster.is_empty() {
        return Err("the human manager's first team has no readable players".to_owned());
    }
    Ok(roster)
}

/// 读取位于 `club` 的俱乐部的球队；每支球队都必须指回该俱乐部。
fn club_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    if !is_user_pointer(club.address) {
        return Err(format!("club {} is not at a user pointer", club.uid));
    }
    let uid = process
        .read_u32(club.address + c.uid)
        .map_err(|error| format!("could not read the club UID: {error}"))?;
    if uid != club.uid {
        return Err(format!("club {} moved (read {uid})", club.uid));
    }
    let Some(list) =
        PointerList::read(process, club.address + c.teams).map_err(|error| error.to_string())?
    else {
        return Ok(Vec::new());
    };
    if list.len() > MOST_TEAMS {
        return Err(format!("club {} lists {} teams", club.uid, list.len()));
    }
    let teams = list.elements(process).map_err(|error| error.to_string())?;
    for &team in &teams {
        if !is_user_pointer(team) {
            return Err(format!(
                "club {}: team {team:#x} is not a user pointer",
                club.uid
            ));
        }
        let owner = process
            .read_u64(team + t.club)
            .map_err(|error| format!("could not read the team's club: {error}"))?;
        if owner != club.address {
            return Err(format!(
                "club {}: team {team:#x} belongs to another club",
                club.uid
            ));
        }
    }
    Ok(teams)
}

/// 读取一支球队名单里的球员，从球员对象直接读取，不经过球员总表。
fn team_players(
    session: &Session,
    team: u64,
    today: Option<FmDate>,
    shifts: &mut HashMap<u64, u64>,
    warn: &mut dyn FnMut(String),
) -> Result<Vec<SquadPlayer>, String> {
    let Some(list) = PointerList::read(&session.process, team + session.layout.team.players)
        .map_err(|error| error.to_string())?
    else {
        return Ok(Vec::new());
    };
    let objects = list
        .elements(&session.process)
        .map_err(|error| error.to_string())?;
    let mut players = Vec::new();
    for object in objects {
        let Some(player) = read_player(session, object, shifts, warn) else {
            continue;
        };
        let name = match (player.first_name, player.last_name) {
            (Some(first), Some(last)) => format!("{first} {last}"),
            (Some(first), None) => first,
            (None, Some(last)) => last,
            (None, None) => format!("UID {}", player.uid),
        };
        let age = player
            .date_of_birth
            .zip(today)
            .and_then(|(birth, today)| birth.age_on(today));
        players.push(SquadPlayer {
            name,
            uid: player.uid,
            age,
            current_ability: player.current_ability,
            potential_ability: player.potential_ability,
        });
    }
    Ok(players)
}
