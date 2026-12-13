//! 单个球员对象 → `Player`，以及 CA 写入。
//!
//! 先用 RTTI 类名确认对象类型，再按类选择人员区块偏移：普通球员用 0，球员兼教练用
//! `0xF8`。关联球队名单里还会出现没有真实能力字段的虚拟球员（灰人），用
//! [`read_player_shift`] 归类后由调用方跳过。
//!
//! 读取字段的顺序是 UID、姓名、出生日期、CA、PA、位置、租借状态；出生日期只用来算
//! 年龄，不进入 [`Player`]。租借状态比较球员效力的球队和合同所属球队的俱乐部：两者
//! 不同且不是关联球队时，按球员所在俱乐部判断租入或租出。类名不对、字段读不出或能力
//! 值超出范围都返回错误，不返回半个球员。
//!
//! 写回 CA 时沿用读取时记下的对象地址和人员区块偏移，先复查 UID 和旧 CA，再确认新 CA
//! 不高于 PA，写完再读回确认。读取和写入在同一次命令行流程里，所以不校验对象类型。
//!
//! 定宽读写见 [`crate::memory`]，CA/PA 校验和年龄计算见 [`crate::ability`]。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{FmDate, PLAYABLE_RATING, POSITIONS, Session, read_name_entry};
use fmlibre_mem::is_user_pointer;
use serde::{Deserialize, Serialize};

use crate::ability::{age_in_tenths, check_ability, validate_abilities};
use crate::club::links_team;
use crate::memory::{read_u16, read_u32, read_u64, write_u16};

/// 普通球员的类名，人员区块用偏移 0。
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";

/// 球员兼教练的类名，人员区块前面多一块，字段整体偏移 `0xF8`。
const PLAYER_COACH_CLASS: &str = "db::ACTUAL_PLAYER_AND_NON_PLAYER";

/// 虚拟球员（灰人）的类名；名单里可能出现，但没有真实能力字段。
const VIRTUAL_PLAYER_CLASS: &str = "db::VIRTUAL_PLAYER";

/// 球员的租借方向。
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Loan {
    /// 从其他俱乐部租入。
    In,
    /// 租出到其他俱乐部。
    Out,
}

/// 名单里读出的球员；只包含这个工具需要的字段，可以显示，也可以直接从桥的 JSON 反序列化。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Player {
    /// 名和姓用空格连接。
    pub(crate) name: String,
    /// 游戏里的球员 UID；同一名球员在名单里只应出现一次。
    pub(crate) uid: u32,
    /// 球员对象地址；只在本次进程内有效，写回 CA 时使用。
    pub(crate) address: u64,
    /// 人员区块偏移；普通球员是 `0`，球员兼教练是 `0xF8`。灰人不会出现在 `Player` 里，
    /// 所以这里实际总是 `Some`。
    pub(crate) kind: Option<u64>,
    /// 年龄，单位十分之一年，例如 `230` 表示 23.0 岁。
    pub(crate) age: u16,
    /// 当前能力 CA，合法范围 `1..=200`。
    pub(crate) current_ability: u16,
    /// 潜在能力 PA，合法范围 `1..=200`，CA 不能高于它。
    pub(crate) potential_ability: u16,
    /// 能踢的位置，评分至少 `PLAYABLE_RATING`，按评分从高到低。
    /// 写回 CA 时调用方不必回传，缺省为空。
    #[serde(default)]
    pub(crate) positions: Vec<String>,
    /// 租借方向：`"in"` 是租入，`"out"` 是租出，`None` 不是租借。
    /// 写回 CA 时调用方不必回传，缺省为 `None`。
    #[serde(default)]
    pub(crate) loan: Option<Loan>,
}

/// 读 RTTI 类名并返回人员区块偏移；灰人返回 `None`。
///
/// 普通球员是 `0`，球员兼教练是 `0xF8`。
///
/// # Errors
///
/// 读不出类名，或类名不是已知的球员类时返回错误。
pub(crate) fn read_player_shift(session: &Session, object: u64) -> Result<Option<u64>, String> {
    let class = class_of(&session.process, &session.plugin, object)
        .ok_or_else(|| format!("player object {object:#x}: could not read the class"))?;
    if class == mangled(PLAYER_CLASS) {
        return Ok(Some(0));
    }
    if class == mangled(PLAYER_COACH_CLASS) {
        return Ok(Some(0xF8));
    }
    if class == mangled(VIRTUAL_PLAYER_CLASS) {
        return Ok(None);
    }
    Err(format!(
        "player object {object:#x} has an unexpected class {class}"
    ))
}

/// 把 15 个位置评分转成能踢的位置；评分相同的按 [`POSITIONS`] 的固定顺序。
pub(crate) fn playable_positions(ratings: &[u8]) -> Vec<String> {
    let mut rated: Vec<(u8, usize)> = ratings
        .iter()
        .enumerate()
        .filter(|&(_, &rating)| rating >= PLAYABLE_RATING)
        .map(|(index, &rating)| (rating, index))
        .collect();
    rated.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    rated
        .into_iter()
        .map(|(_, index)| POSITIONS[index].to_owned())
        .collect()
}

/// 判断球员是租入还是租出；不是租借时返回 `None`。
///
/// 游戏把租借记成“效力的球队”和“合同所属球队”属于不同俱乐部。两者属于同一俱乐部，
/// 或前者是后者的关联球队（例如 B 队）时不算租借。`listed_by` 是读取名单的俱乐部，
/// 球员效力于它时是租入，否则是租出。
fn read_loan(
    session: &Session,
    object: u64,
    shift: u64,
    listed_by: u64,
) -> Result<Option<Loan>, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let at = |offset: u64| object + p.at(offset, shift);
    let plays_for = read_u64(process, at(p.team))?;
    let contract = read_u64(process, at(p.contract))?;
    if !is_user_pointer(plays_for) || !is_user_pointer(contract) {
        return Ok(None);
    }
    let employer_team = read_u64(process, contract + session.layout.contract.team)?;
    if !is_user_pointer(employer_team) {
        return Ok(None);
    }
    let club_of = |team: u64| -> Result<Option<u64>, String> {
        let club = read_u64(process, team + session.layout.team.club)?;
        Ok(is_user_pointer(club).then_some(club))
    };
    let Some(playing) = club_of(plays_for)? else {
        return Ok(None);
    };
    let Some(employer) = club_of(employer_team)? else {
        return Ok(None);
    };
    if playing == employer || links_team(session, employer, plays_for)? {
        return Ok(None);
    }
    Ok(Some(if playing == listed_by {
        Loan::In
    } else {
        Loan::Out
    }))
}

/// 把 `object` 当作球员读取：先按 RTTI 类名选择偏移，再读取字段。
///
/// 读取顺序固定为 UID、姓名、出生日期、CA、PA、位置、租借状态；出生日期只用于计算
/// 年龄，不进入 `Player`。灰人没有真实能力字段，直接返回 `Ok(None)`，由调用方跳过。
/// `listed_by` 是读取名单的俱乐部，用来判断租入还是租出。
///
/// # Errors
///
/// 类名不对、任一字段读不出、游戏日期缺失、出生日期无效、年龄不在合法范围，或 CA/PA
/// 校验失败时返回错误。不会返回缺字段的球员。
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    listed_by: u64,
) -> Result<Option<Player>, String> {
    let (process, p) = (&session.process, &session.layout.player);
    let Some(shift) = read_player_shift(session, object)? else {
        return Ok(None);
    };
    let at = |offset: u64| object + p.at(offset, shift);
    let uid = read_u32(process, at(p.uid))?;
    let first_name = read_name_entry(process, read_u64(process, at(p.first_name))?)
        .ok_or_else(|| format!("player object {object:#x}: could not read the first name"))?;
    let last_name = read_name_entry(process, read_u64(process, at(p.last_name))?)
        .ok_or_else(|| format!("player object {object:#x}: could not read the last name"))?;
    let date_of_birth = FmDate::from_raw(
        read_u16(process, at(p.date_of_birth))?,
        read_u16(process, at(p.date_of_birth + 2))?,
    )
    .ok_or_else(|| format!("player object {object:#x}: the date of birth is empty"))?;
    let today = session
        .game_date()
        .ok_or("the in-game date was not found")?;
    let current_ability = read_u16(process, at(p.current_ability))?;
    let potential_ability = read_u16(process, at(p.potential_ability))?;
    let ratings = process
        .read_bytes(at(p.positions), POSITIONS.len())
        .map_err(|error| format!("could not read the positions: {error}"))?;
    let positions = playable_positions(&ratings);
    let loan = read_loan(session, object, shift, listed_by)?;
    let age =
        age_in_tenths(date_of_birth, today).map_err(|error| format!("player {uid}: {error}"))?;
    validate_abilities(current_ability, potential_ability)
        .map_err(|error| format!("player {uid}: {error}"))?;
    Ok(Some(Player {
        name: format!("{first_name} {last_name}"),
        uid,
        address: object,
        kind: Some(shift),
        age,
        current_ability,
        potential_ability,
        positions,
        loan,
    }))
}

/// 写回 CA：用球员读取时记下的地址和人员区块偏移定位字段，新 CA 不能高于 PA，
/// 写完再读回确认。
///
/// 读取和实际写入在同一次命令行流程里，间隔很短，但仍会复查 UID 和旧 CA，避免读档后
/// 把 CA 写到复用同一地址的其他对象上。不校验对象类型。
/// 顺序是：确认会话可写、检查新 CA 范围、选择人员区块偏移、复查 UID 和旧 CA、读 PA、
/// 写入、回读。
///
/// # Errors
///
/// 会话只读、新 CA 不在 `1..=200`、球员是灰人、UID 或旧 CA 与计划不一致、PA 读不出、
/// 新 CA 高于 PA，或写入后回读不一致时返回错误。任一步失败都不会重试。
pub(crate) fn write_player_ca(
    session: &Session,
    player: &Player,
    new_ca: u16,
) -> Result<(), String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    check_ability(new_ca)?;
    let (process, p) = (&session.process, &session.layout.player);
    let Some(shift) = player.kind else {
        return Err(format!(
            "player {}: virtual players have no ability fields",
            player.uid
        ));
    };
    let at = |offset| player.address + p.at(offset, shift);
    let uid = read_u32(process, at(p.uid))?;
    if uid != player.uid {
        return Err(format!(
            "player {}: the object at {:#x} now has UID {uid}",
            player.uid, player.address
        ));
    }
    let current = read_u16(process, at(p.current_ability))?;
    if current != player.current_ability {
        return Err(format!(
            "player {}: CA changed from {} to {current}",
            player.uid, player.current_ability
        ));
    }
    let potential = read_u16(process, at(p.potential_ability))?;
    if new_ca > potential {
        return Err(format!(
            "player {}: new CA {new_ca} is higher than PA {potential}",
            player.uid
        ));
    }
    let ca_at = at(p.current_ability);
    write_u16(process, ca_at, new_ca)?;
    let after = read_u16(process, ca_at)?;
    if after != new_ca {
        return Err(format!(
            "player {}: wrote CA {new_ca}, read back {after}",
            player.uid
        ));
    }
    Ok(())
}
