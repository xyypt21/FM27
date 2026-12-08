//! 从俱乐部自己的球队列表和球队名单读取球员；同一名球员出现在多支球队名单里时报错。

use std::collections::HashSet;

use fmlibre_core::{FmDate, Session};

use crate::human::{Club, human_clubs};
use crate::players::{Player, read_player, read_player_uid, write_current_ability};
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

/// 把读到的球员整理成输出行。
fn squad_player(player: Player) -> SquadPlayer {
    SquadPlayer {
        name: format!("{} {}", player.first_name, player.last_name),
        uid: player.uid,
        date_of_birth: player.date_of_birth,
        current_ability: player.current_ability,
        potential_ability: player.potential_ability,
    }
}

/// 人类经理执教俱乐部的所有球队里的所有球员。
///
/// 只沿游戏自己的指针读取：人类俱乐部 → 俱乐部的球队列表 → 每支球队 → 球队名单。
pub fn human_team_players(session: &Session) -> Result<Vec<SquadPlayer>, String> {
    let mut roster = Vec::new();
    for object in human_team_objects(session)? {
        roster.push(squad_player(read_player(session, object)?));
    }
    if roster.is_empty() {
        return Err("the human manager's teams have no readable players".to_owned());
    }
    Ok(roster)
}

/// 收集人类经理执教的所有球队的球员对象，同一名球员出现在多支球队名单里时报错。
fn human_team_objects(session: &Session) -> Result<Vec<u64>, String> {
    let mut seen = HashSet::new();
    let mut objects = Vec::new();
    for club in human_clubs(session)? {
        for team in club_teams(session, &club)? {
            let list = PointerList::read(&session.process, team + session.layout.team.players)
                .map_err(|error| error.to_string())?
                .ok_or_else(|| format!("team {team:#x}: its players list is not a valid list"))?;
            for object in list
                .elements(&session.process)
                .map_err(|error| error.to_string())?
            {
                if !seen.insert(object) {
                    return Err(format!(
                        "player object {object:#x} appears in more than one team (again in team {team:#x})"
                    ));
                }
                objects.push(object);
            }
        }
    }
    Ok(objects)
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

/// 把 UID 为 `uid` 的人类球队球员的 CA 增加 `delta`，但不超过 PA。
///
/// 返回改动后的球员。`session` 必须以读写方式打开，见
/// [`connect_writable`](crate::connect_writable)。
pub fn boost_player_ability(
    session: &Session,
    uid: u32,
    delta: i16,
) -> Result<SquadPlayer, String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    let mut object = None;
    for candidate in human_team_objects(session)? {
        if read_player_uid(session, candidate)? == uid {
            object = Some(candidate);
            break;
        }
    }
    let object =
        object.ok_or_else(|| format!("player {uid}: not found in the human manager's teams"))?;

    let player = read_player(session, object)?;
    let after = capped_ability(uid, player.current_ability, player.potential_ability, delta)?;
    if after != player.current_ability {
        write_current_ability(session, object, after)?;
    }

    let mut changed = squad_player(player);
    changed.current_ability = after;
    Ok(changed)
}

/// 计算增加后的 CA：正数不超过 PA，负数不低于 0。
fn capped_ability(uid: u32, before: u16, potential: i16, delta: i16) -> Result<u16, String> {
    let potential = i32::from(potential);
    if potential <= 0 {
        return Err(format!(
            "player {uid}: potential ability {potential} is a range, so its ceiling is unknown"
        ));
    }
    let before = i32::from(before);
    let after = if delta >= 0 {
        (before + i32::from(delta)).min(potential).max(before)
    } else {
        (before + i32::from(delta)).max(0)
    };
    Ok(after as u16)
}

#[cfg(test)]
mod tests {
    use super::capped_ability;

    #[test]
    fn increases_without_passing_potential() {
        assert_eq!(capped_ability(1, 100, 140, 1), Ok(101));
    }

    #[test]
    fn stops_at_potential() {
        assert_eq!(capped_ability(1, 139, 140, 1), Ok(140));
        assert_eq!(capped_ability(1, 140, 140, 1), Ok(140));
    }

    #[test]
    fn never_lowers_a_current_ability_above_potential() {
        assert_eq!(capped_ability(1, 150, 140, 1), Ok(150));
    }

    #[test]
    fn rejects_a_potential_range() {
        assert!(capped_ability(1, 100, -5, 1).is_err());
    }
}
