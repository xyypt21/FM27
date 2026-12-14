//! 人类经理控制的所有球队和球员的聚合。
//!
//! 入口是 [`read_players`]：先合并主控俱乐部自己的球队和关联球队，再遍历这些球队的
//! 名单读取球员。俱乐部和球队的定位在 [`crate::club`]，单个球员的读取在
//! [`crate::players`]。
//!
//! 球队地址或球员 UID 重复时报错，不静默去重。读取只沿游戏自己的指针进行：训练
//! 经理 → keeper → 俱乐部 → 球队列表 → 球员名单。灰人在
//! [`crate::players::read_player`] 里返回 `None`，这里直接跳过。本模块只负责合并、
//! 展开和重复检测，不解释球员字段。

use crate::Player;
use fmlibre_core::Session;

use crate::club::{read_affiliated_teams, read_managed_club, read_team_list};
use crate::players::read_player;
use crate::upstream::PointerList;

/// 人类经理控制的所有球队里的所有球员。
///
/// 球队包括主控俱乐部自己的球队和关联球队列表里的球队。球员只沿游戏自己的指针读取：
/// 球队 → 球队名单 → 球员对象。灰人返回 `None`，不进入结果。球队列表会传给
/// [`read_player`]，用来判断租入和租出。
///
/// # Errors
///
/// 定位俱乐部或球队失败、球队列表不合法、球队地址或球员 UID 重复、球队名单不是合法
/// 列表，或球员字段读不出时返回错误。没有任何真实球员时也返回错误，由
/// [`validate_unique`] 报告空列表。
pub(crate) fn read_players(session: &Session) -> Result<Vec<Player>, String> {
    let club = read_managed_club(session)?;
    let mut teams = read_team_list(session, club, session.layout.club.teams)?;
    teams.extend(read_affiliated_teams(session, club)?);
    validate_unique(&teams)?;
    let mut roster = Vec::new();
    for &team in &teams {
        let list = PointerList::read(&session.process, team + session.layout.team.players)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("team {team:#x}: its players list is not a valid list"))?;
        for object in list
            .elements(&session.process)
            .map_err(|error| error.to_string())?
        {
            if let Some(player) = read_player(session, object, &teams)? {
                roster.push(player);
            }
        }
    }
    let uids: Vec<u64> = roster
        .iter()
        .map(|player| u64::from(player.uid()))
        .collect();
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
