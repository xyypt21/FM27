//! 从球队名单里的球员对象直接读取，不经过游戏的球员总表。

use std::collections::HashMap;

use fmlibre_core::{
    ContractLayout, FmDate, PLAYABLE_RATING, POSITIONS, PlayerLayout, Session, read_fm_string, read_name_entry,
};
use fmlibre_mem::{Process, is_user_pointer};

use crate::names;

/// 从某支球队的名单中读出的球员：只包含成长工具需要的字段，以及对象地址，
/// 这样后续写入时无需再次读取名单。
#[derive(Debug, Clone)]
pub struct TeamPlayer {
    pub uid: u32,
    pub name: String,
    pub date_of_birth: Option<FmDate>,
    pub current_ability: u16,
    pub potential_ability: i16,
    /// 俱乐部是否已将他挂牌出售，以及是否列入租借名单。
    pub transfer_listed: bool,
    pub loan_listed: bool,
    /// 他能踢的位置（评分至少为 [`PLAYABLE_RATING`]），按能力从高到低，使用 [`POSITIONS`] 的键。
    pub positions: Vec<&'static str>,
    /// 他目前效力的球队（指针可读时）；用于判断球员是否被租借到其他俱乐部。
    pub team: Option<u64>,
    /// 合同所属的球队（指针可读时）；用于识别租借在外的球员的雇主。
    pub employer_team: Option<u64>,
    pub address: u64,
    /// 该对象的人员区块偏移量（见 [`PlayerLayout::person_block_shifts`]）。
    pub shift: u64,
}

/// 把 `object` 当作球员读取，并按对象类名缓存找到的偏移量到 `shifts`。
pub(crate) fn read_player(session: &Session, object: u64, shifts: &mut HashMap<u64, u64>) -> Option<TeamPlayer> {
    let (process, p, c) = (&session.process, &session.layout.player, &session.layout.contract);
    if !is_user_pointer(object) {
        return None;
    }
    let class = process.read_u64(object).ok()?;
    let shift = *shifts.entry(class).or_insert_with(|| person_shift(process, p, c, object));
    let at = |offset: u64| object + p.at(offset, shift);
    let uid = process.read_u32(at(p.uid)).ok().filter(|&uid| uid != 0)?;
    let u16_at =
        |offset: u64| process.read_bytes(at(offset), 2).ok().map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]));
    let u64_at = |offset: u64| process.read_u64(at(offset)).unwrap_or(0);
    let positions = process
        .read_bytes(at(p.positions), POSITIONS.len())
        .ok()
        .map(|bytes| {
            let mut ratings = [0u8; POSITIONS.len()];
            ratings.copy_from_slice(&bytes);
            natural_positions(&ratings)
        })
        .unwrap_or_default();
    let team = Some(u64_at(p.team)).filter(|&team| is_user_pointer(team));
    let contract = Some(u64_at(p.contract)).filter(|&contract| is_user_pointer(contract));
    let employer_team =
        contract.and_then(|contract| process.read_u64(contract + c.team).ok()).filter(|&team| is_user_pointer(team));
    let listing = contract
        .and_then(|contract| process.read_bytes(contract + c.listing, 1).ok())
        .and_then(|bytes| bytes.first().copied())
        .unwrap_or(0);
    let full_name = read_fm_string(process, u64_at(p.full_name));
    let (common, first, last) = (
        read_name_entry(process, u64_at(p.common_name)),
        read_name_entry(process, u64_at(p.first_name)),
        read_name_entry(process, u64_at(p.last_name)),
    );
    let english = display_name(common.as_deref(), first.as_deref(), last.as_deref(), full_name.as_deref(), uid);
    Some(TeamPlayer {
        uid,
        name: chinese_name(session, u64_at(p.nation), common.as_deref(), first.as_deref(), last.as_deref())
            .unwrap_or(english),
        date_of_birth: FmDate::from_raw(u16_at(p.date_of_birth)?, u16_at(p.date_of_birth + 2)?),
        current_ability: u16_at(p.current_ability)?,
        potential_ability: u16_at(p.potential_ability)? as i16,
        transfer_listed: listing & 1 != 0,
        loan_listed: listing & 2 != 0,
        positions,
        team,
        employer_team,
        address: object,
        shift,
    })
}

/// 判断该对象的人员区块偏移：找到合同指回身份区块的那个候选。
/// 所有候选都对不上时回退到 0，普通球员因此仍能读取。
fn person_shift(process: &Process, p: &PlayerLayout, c: &ContractLayout, object: u64) -> u64 {
    p.person_block_shifts.iter().copied().find(|&shift| contract_points_back(process, p, c, object, shift)).unwrap_or(0)
}

/// 该候选偏移下，合同是否指回本对象的身份区块。
///
/// 合同保存着身份区块的起始地址；读对偏移时两个独立字段必然吻合：
///
/// ```text
/// contract + c.owner == object + p.identity() + shift
/// ```
///
/// `contract` 从 `object + p.contract + shift` 读出，因此仍然要逐个候选尝试；
/// 但对上就足够确定，不需要再给生日或姓名打分。
fn contract_points_back(process: &Process, p: &PlayerLayout, c: &ContractLayout, object: u64, shift: u64) -> bool {
    let at = |offset: u64| object + p.at(offset, shift);
    let Ok(contract) = process.read_u64(at(p.contract)) else {
        return false;
    };
    is_user_pointer(contract)
        && process.read_u64(contract + c.owner).is_ok_and(|owner| owner == object + p.identity() + shift)
}

/// 评分至少为 [`PLAYABLE_RATING`] 的位置，按能力从高到低。
fn natural_positions(ratings: &[u8; POSITIONS.len()]) -> Vec<&'static str> {
    let mut playable: Vec<(u8, usize)> =
        ratings.iter().enumerate().filter(|&(_, &r)| r >= PLAYABLE_RATING).map(|(i, &r)| (r, i)).collect();
    playable.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    playable.into_iter().map(|(_, i)| POSITIONS[i]).collect()
}

/// 游戏显示的英文姓名：优先常用名，其次名和姓，再次全名，都没有时用 UID。
fn display_name(common: Option<&str>, first: Option<&str>, last: Option<&str>, full: Option<&str>, uid: u32) -> String {
    common
        .map(str::to_owned)
        .or_else(|| match (first, last) {
            (Some(first), Some(last)) => Some(format!("{first} {last}")),
            (first, last) => first.or(last).map(str::to_owned),
        })
        .or_else(|| full.map(str::to_owned))
        .unwrap_or_else(|| format!("UID {uid}"))
}

/// 从游戏安装目录的中文语言库查姓名；查不到时返回 `None`，调用方保留英文名。
fn chinese_name(
    session: &Session,
    nation: u64,
    common: Option<&str>,
    first: Option<&str>,
    last: Option<&str>,
) -> Option<String> {
    let names = names::for_session(session)?;
    let (nation_id, nation_name) = nation_details(session, nation);
    let east_asian = nation_name.as_deref().is_some_and(names::is_east_asian_nation);
    names.chinese(first, last, common, nation_id, east_asian)
}

/// 读取国籍对象里的语言库编号和国籍名称。
///
/// 语言库的编号在国籍对象 `+0x08`，与 layout 里的图形包 UID 不同；读不到编号时
/// 只按姓名唯一性匹配。国籍名称用于判断姓名是否按“姓+名”排列。
fn nation_details(session: &Session, nation: u64) -> (Option<u8>, Option<String>) {
    if !is_user_pointer(nation) {
        return (None, None);
    }
    let process = &session.process;
    let id = process.read_u32(nation + names::NATION_ID).ok().and_then(|id| u8::try_from(id).ok());
    let name = process
        .read_u64(nation + session.layout.nation.name)
        .ok()
        .filter(|&pointer| is_user_pointer(pointer))
        .and_then(|pointer| read_fm_string(process, pointer));
    (id, name)
}
