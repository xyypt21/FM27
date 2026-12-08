//! 从俱乐部自己的球队列表和球队名单读取球员。

use std::collections::HashSet;

use fmlibre_core::{FmDate, Session};

use crate::human::{Club, human_clubs};
use crate::players::read_player;
use crate::read::{read_u32, read_u64};
use crate::upstream::PointerList;

/// 一个俱乐部最多允许的球队数；俱乐部通常只有几支。
const MOST_TEAMS: u64 = 16;

/// 名单里的一名球员，按显示需要整理好的字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquadPlayer {
    /// 名和姓，读取时已确认都能读出。
    pub name: String,
    pub uid: u32,
    /// 按游戏当前日期算出的整岁年龄。
    pub age: u16,
    pub current_ability: u16,
    /// 负数表示潜力是一个范围，按补码重新解释。
    pub potential_ability: i16,
}

/// 人类经理执教俱乐部的所有球队里的所有球员，按 UID 去重。
///
/// 只沿游戏自己的指针读取：人类俱乐部 → 俱乐部的球队列表 → 每支球队 → 球队名单。
pub fn human_team_players(session: &Session) -> Result<Vec<SquadPlayer>, String> {
    let today = session
        .game_date()
        .ok_or_else(|| "could not read the game date".to_owned())?;
    let mut roster = Vec::new();
    let mut seen = HashSet::new();
    for club in human_clubs(session)? {
        for team in club_teams(session, &club)? {
            for player in team_players(session, team, today)? {
                if seen.insert(player.uid) {
                    roster.push(player);
                }
            }
        }
    }
    if roster.is_empty() {
        return Err("the human manager's teams have no readable players".to_owned());
    }
    Ok(roster)
}

/// 读取位于 `club` 的俱乐部的球队；每支球队都必须指回该俱乐部。
fn club_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String> {
    let (process, c, t) = (&session.process, &session.layout.club, &session.layout.team);
    let uid = read_u32(process, club.address + c.uid)?;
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

/// 读取一支球队名单里的球员，从球员对象直接读取，不经过球员总表。
fn team_players(session: &Session, team: u64, today: FmDate) -> Result<Vec<SquadPlayer>, String> {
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
        let player = read_player(session, object)?;
        let name = format!("{} {}", player.first_name, player.last_name);
        let age = player.date_of_birth.age_on(today).ok_or_else(|| {
            format!(
                "player {}: the date of birth is after the game date",
                player.uid
            )
        })?;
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
