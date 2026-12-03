//! 从单个球员对象读取数据，不依赖游戏的球员总表。
//!
//! 这是 `fmlibre-core` 为阵容界面所做的定向读取的副本，让成长工具可以读取球队名单，而无需 core 暴露该接口。

use std::collections::HashMap;

use fmlibre_core::{
    ContractLayout, FmDate, PLAYABLE_RATING, POSITIONS, PlayerLayout, is_name_like, read_fm_string, read_name_entry,
};
use fmlibre_mem::{Process, is_user_pointer};

/// 从某支球队的名单中读出的球员，不经过游戏的球员总表：只包含成长工具需要的字段，以及对象地址，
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
pub(crate) fn read_player(
    process: &Process,
    p: &PlayerLayout,
    c: &ContractLayout,
    object: u64,
    shifts: &mut HashMap<u64, u64>,
) -> Option<TeamPlayer> {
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
    Some(TeamPlayer {
        uid,
        name: display_name(common, first, last, full_name.as_ref(), uid),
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

/// 生日最晚的合理年份，与上游校准使用同一个上限。
const LATEST_BIRTH_YEAR: u16 = 2100;

/// 返回评分至少为 [`PLAYABLE_RATING`] 的位置，按评分从高到低排列。
fn natural_positions(ratings: &[u8; POSITIONS.len()]) -> Vec<&'static str> {
    let mut playable: Vec<(u8, usize)> =
        ratings.iter().enumerate().filter(|&(_, &r)| r >= PLAYABLE_RATING).map(|(i, &r)| (r, i)).collect();
    playable.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    playable.into_iter().map(|(_, i)| POSITIONS[i]).collect()
}

/// FM 显示的姓名：优先常用名，其次名 + 姓，再次完整姓名。
fn display_name(
    common: Option<String>,
    first: Option<String>,
    last: Option<String>,
    full: Option<&String>,
    uid: u32,
) -> String {
    common
        .or_else(|| match (first, last) {
            (Some(first), Some(last)) => Some(format!("{first} {last}")),
            (first, last) => first.or(last),
        })
        .or_else(|| full.cloned())
        .unwrap_or_else(|| format!("UID {uid}"))
}

/// 判断该对象的人员区块偏移：给每个候选打分，取得分最高的一个。
/// 分数相同时保留较小的偏移，普通球员因此优先。
fn person_shift(process: &Process, p: &PlayerLayout, c: &ContractLayout, object: u64) -> u64 {
    let mut best = (0, 0);
    for &shift in &p.person_block_shifts {
        let score = shift_score(process, p, c, object, shift);
        if score > best.0 {
            best = (score, shift);
        }
    }
    best.1
}

/// 某个候选偏移的可信度，0 表示基本可以排除。
///
/// 只有随人员区块移动的字段参与判断，因此不同候选会得到不同结果：
///
/// - 合同必须指回本对象的身份区块，这是最强判据：偏移读对时两个独立字段必然吻合；
/// - 生日必须是真实日期：一年中的第 1..=366 天，年份在合理范围内；
/// - 姓名片段只是辅助，不能单独决定结果。
fn shift_score(process: &Process, p: &PlayerLayout, c: &ContractLayout, object: u64, shift: u64) -> u32 {
    let at = |offset: u64| object + p.at(offset, shift);
    if !process.read_u32(at(p.uid)).is_ok_and(|uid| uid != 0) {
        return 0;
    }
    let mut score = 1;

    // 合同保存着身份区块的起始地址；读对偏移时它必须等于 object + identity + shift。
    if let Ok(contract) = process.read_u64(at(p.contract))
        && is_user_pointer(contract)
        && process.read_u64(contract + c.owner).is_ok_and(|owner| owner == object + p.identity() + shift)
    {
        score += 8;
    }

    // 生日是真实日期时加分：读错偏移通常得到 0、越界的日或荒唐的年份。
    // 与上游校准一致：`FmDate::from_raw` 校验日，年份上限为 [`LATEST_BIRTH_YEAR`]。
    if let Ok(bytes) = process.read_bytes(at(p.date_of_birth), 4)
        && let Some(born) =
            FmDate::from_raw(u16::from_le_bytes([bytes[0], bytes[1]]), u16::from_le_bytes([bytes[2], bytes[3]]))
        && born.year <= LATEST_BIRTH_YEAR
    {
        score += 4;
    }

    score + name_score(process, p, object, shift)
}

/// 在 `shift` 下能读出多少个像名字的姓名片段（完整姓名、名、姓）；UID 未设置时返回 0。
/// 单独看它并不可靠，只作为 [`shift_score`] 的辅助信号。
fn name_score(process: &Process, p: &PlayerLayout, object: u64, shift: u64) -> u32 {
    if !process.read_u32(object + p.at(p.uid, shift)).is_ok_and(|uid| uid != 0) {
        return 0;
    }
    let pointer_at = |offset: u64| process.read_u64(object + p.at(offset, shift)).unwrap_or(0);
    let named = |text: Option<String>| u32::from(text.is_some_and(|t| is_name_like(&t)));
    named(read_fm_string(process, pointer_at(p.full_name)))
        + named(read_name_entry(process, pointer_at(p.first_name)))
        + named(read_name_entry(process, pointer_at(p.last_name)))
}
