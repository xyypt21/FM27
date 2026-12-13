//! 人类经理控制的所有球队和球员的聚合。
//!
//! 入口是 [`read_managed_teams`] 和 [`read_players`]：前者合并主控俱乐部自己的球队
//! 和关联球队，后者遍历这些球队的名单读取球员。俱乐部和球队的定位在
//! [`crate::club`]，单个球员的读取在 [`crate::players`]。
//!
//! 球队地址或球员 UID 重复时报错，不静默去重。读取只沿游戏自己的指针进行：训练
//! 经理 → keeper → 俱乐部 → 球队列表 → 球员名单。灰人在
//! [`crate::players::read_player`] 里返回 `None`，这里直接跳过。本模块只负责合并、
//! 展开和重复检测，不解释球员字段。

use fmlibre_core::Session;

use crate::club::{read_affiliated_teams, read_managed_club, read_team_list};
use crate::memory::read_u64;
use crate::players::{Player, read_player};
use crate::upstream::PointerList;

/// 人类经理控制的所有球队：主控俱乐部自己的球队，加上俱乐部关联球队列表里的球队。
///
/// 关联球队本身就是 `db::TEAM`，直接进入结果，不再转换成所属俱乐部，也不再去对方的
/// 球队列表里展开。合并后对球队地址检测重复。
///
/// # Errors
///
/// 定位俱乐部或球队失败、球队列表不合法，或同一支球队出现两次时返回错误。
pub(crate) fn read_managed_teams(session: &Session) -> Result<Vec<u64>, String> {
    let club = read_managed_club(session)?;
    let mut addresses = read_team_list(session, club, session.layout.club.teams)?;
    addresses.extend(read_affiliated_teams(session, club)?);
    validate_unique(&addresses)?;
    Ok(addresses)
}

/// 人类经理控制的所有球队里的所有球员。
///
/// 只沿游戏自己的指针读取：球队 → 球队名单 → 球员对象。灰人返回 `None`，不进入结果。
///
/// # Errors
///
/// 合并球队失败、球队名单不是合法列表、球员字段读不出，或同一名球员出现在多支球队
/// 名单里时返回错误。没有任何真实球员时也返回错误，由 [`validate_unique`] 报告空列表。
pub(crate) fn read_players(session: &Session) -> Result<Vec<Player>, String> {
    let mut roster = Vec::new();
    for team in read_managed_teams(session)? {
        let club = read_u64(&session.process, team + session.layout.team.club)?;
        let list = PointerList::read(&session.process, team + session.layout.team.players)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("team {team:#x}: its players list is not a valid list"))?;
        for object in list
            .elements(&session.process)
            .map_err(|error| error.to_string())?
        {
            if let Some(player) = read_player(session, object, club)? {
                roster.push(player);
            }
        }
    }
    let uids: Vec<u64> = roster.iter().map(|player| u64::from(player.uid)).collect();
    validate_unique(&uids)?;
    Ok(roster)
}

/// 检查列表：空列表和重复值都报错。
///
/// 只接收 `u64`，俱乐部地址、球队地址和球员 UID 都可以先转成 `u64` 再传入。调用方
/// 先把条目收集完，最后调用一次。
///
/// # Errors
///
/// 列表为空，或同一个值出现两次时返回错误。
pub(crate) fn validate_unique(values: &[u64]) -> Result<(), String> {
    if values.is_empty() {
        return Err("the list is empty".to_owned());
    }
    for (index, value) in values.iter().enumerate() {
        if values[..index].contains(value) {
            return Err(format!("{value:#x} appears more than once"));
        }
    }
    Ok(())
}
