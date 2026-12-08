//! 从俱乐部自己的球队列表和球队名单读取球员。

use std::collections::HashSet;

use fmlibre_core::{FmDate, Session};

use crate::human::{Club, human_clubs};
use crate::players::{read_player, write_current_ability};
use crate::read_u64;
use crate::upstream::PointerList;

/// 名单里的一名球员，按显示需要整理好的字段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SquadPlayer {
    /// 名和姓，读取时已确认都能读出。
    pub name: String,
    pub uid: u32,
    /// 出生日期。
    pub date_of_birth: FmDate,
    pub current_ability: u16,
    /// 负数表示潜力是一个范围，按补码重新解释。
    pub potential_ability: i16,
}

/// 人类经理执教俱乐部的所有球队里的所有球员。
///
/// 只沿游戏自己的指针读取：人类俱乐部 → 俱乐部的球队列表 → 每支球队 → 球队名单。
pub fn human_team_players(session: &Session) -> Result<Vec<SquadPlayer>, String> {
    let mut roster = Vec::new();
    for club in human_clubs(session)? {
        for team in club_teams(session, &club)? {
            roster.extend(team_players(session, team)?);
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

/// 读取一支球队名单里的球员，从球员对象直接读取，不经过球员总表。
fn team_players(session: &Session, team: u64) -> Result<Vec<SquadPlayer>, String> {
    let mut players = Vec::new();
    for object in team_objects(session, team)? {
        let player = read_player(session, object)?;
        let name = format!("{} {}", player.first_name, player.last_name);
        players.push(SquadPlayer {
            name,
            uid: player.uid,
            date_of_birth: player.date_of_birth,
            current_ability: player.current_ability,
            potential_ability: player.potential_ability,
        });
    }
    Ok(players)
}

/// 读出一支球队名单里的球员对象地址。
fn team_objects(session: &Session, team: u64) -> Result<Vec<u64>, String> {
    let list = PointerList::read(&session.process, team + session.layout.team.players)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("team {team:#x}: its players list is not a valid list"))?;
    list.elements(&session.process)
        .map_err(|error| error.to_string())
}

/// 把人类经理执教的所有球队球员的 CA 增加 `delta`，返回改动的球员数。
///
/// 同一名球员出现在多支球队名单里时只改一次。`session` 必须以读写方式打开，
/// 见 [`connect_writable`](crate::connect_writable)。
pub fn boost_human_team_abilities(session: &Session, delta: i16) -> Result<usize, String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    let mut seen = HashSet::new();
    let mut changed = 0;
    for club in human_clubs(session)? {
        for team in club_teams(session, &club)? {
            for object in team_objects(session, team)? {
                if !seen.insert(object) {
                    continue;
                }
                let player = read_player(session, object)?;
                let ability = i32::from(player.current_ability) + i32::from(delta);
                let ability = u16::try_from(ability).map_err(|_| {
                    format!("player {}: ability {ability} is out of range", player.uid)
                })?;
                write_current_ability(session, object, ability)?;
                changed += 1;
            }
        }
    }
    if changed == 0 {
        return Err("the human manager's teams have no readable players".to_owned());
    }
    Ok(changed)
}
