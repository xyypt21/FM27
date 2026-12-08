//! 从俱乐部自己的球队列表和球队名单读取球员；同一名球员出现在多支球队名单里时报错。

use std::collections::HashSet;

use fmlibre_core::{FmDate, Session};

use crate::human::{Club, human_clubs};
use crate::players::{Player, read_player, write_current_ability};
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
    pub potential_ability: u16,
}

/// 年龄上限；百分比固定，超过 `growth_age` 的球员不改。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityAges {
    /// 23 岁及以下可以增加 CA。
    pub growth_age: u16,
    /// 21 岁及以下最多到 PA 的 90%。
    pub ninety_age: u16,
    /// 19 岁及以下最多到 PA 的 80%。
    pub eighty_age: u16,
    /// 17 岁及以下最多到 PA 的 70%。
    pub seventy_age: u16,
}

impl Default for AbilityAges {
    fn default() -> Self {
        Self {
            growth_age: 23,
            ninety_age: 21,
            eighty_age: 19,
            seventy_age: 17,
        }
    }
}

impl AbilityAges {
    /// 返回这个年龄的 CA 上限；超过 `growth_age` 返回 `None`。
    fn ceiling(self, age: u16, potential: u16) -> Option<u16> {
        let percent = if age <= self.seventy_age {
            70
        } else if age <= self.eighty_age {
            80
        } else if age <= self.ninety_age {
            90
        } else if age <= self.growth_age {
            100
        } else {
            return None;
        };
        Some((u32::from(potential) * percent / 100) as u16)
    }

    fn validate(self) -> Result<Self, String> {
        if self.seventy_age <= self.eighty_age
            && self.eighty_age <= self.ninety_age
            && self.ninety_age <= self.growth_age
        {
            Ok(self)
        } else {
            Err(format!(
                "age limits must satisfy seventy <= eighty <= ninety <= growth, got {}/{}/{}/{}",
                self.seventy_age, self.eighty_age, self.ninety_age, self.growth_age
            ))
        }
    }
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

/// 把人类经理执教的所有 23 岁及以下球员的 CA 增加 `delta`，按年龄限制不超过 PA 的固定比例。
///
/// `ages` 可以调整各年龄上限，百分比固定。`session` 必须以读写方式打开，见
/// [`connect_writable`](crate::connect_writable)。返回实际改动的球员数。
pub fn boost_human_team_abilities(
    session: &Session,
    delta: i16,
    ages: AbilityAges,
) -> Result<usize, String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    let ages = ages.validate()?;
    let today = session
        .game_date()
        .ok_or("the in-game date was not found")?;

    let mut changed = 0;
    for object in human_team_objects(session)? {
        let player = read_player(session, object)?;
        let age = player.date_of_birth.age_on(today).ok_or_else(|| {
            format!(
                "player {}: the date of birth is after the in-game date",
                player.uid
            )
        })?;
        let Some(ceiling) = ages.ceiling(age, player.potential_ability) else {
            continue;
        };
        let before = i32::from(player.current_ability);
        let after = if delta >= 0 {
            (before + i32::from(delta))
                .min(i32::from(ceiling))
                .max(before)
        } else {
            (before + i32::from(delta)).max(0)
        } as u16;
        if after != player.current_ability {
            write_current_ability(session, object, after)?;
            changed += 1;
        }
    }
    Ok(changed)
}
