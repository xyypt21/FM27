//! 读取游戏已同意、将在之后某天执行的转会和租借。

use std::collections::HashMap;

use fmlibre_core::{FmDate, MoveError, Session, rtti};
use fmlibre_mem::is_user_pointer;

use crate::players::{TeamPlayer, read_player};
use crate::pointer_list::PointerList;

/// 转会经理的报价列表最多允许的条目数。
const MOST_OFFERS: u64 = 200_000;
/// 在目前已读取的版本中，转会经理的静态指针位于训练经理之前这个距离。
const TRAINING_TO_TRANSFER: u64 = 0x9C8;
/// 报价已同意、正在等待转会日期时的状态值。
const AGREED: u8 = 19;
/// 租借报价的类型值。
const LOAN: u8 = 1;

/// 游戏已同意、将在之后某天执行的转会或租借。
#[derive(Debug, Clone)]
pub struct AgreedMove {
    /// 球员，从报价指向的对象读取。
    pub player: TeamPlayer,
    pub uid: u32,
    pub name: String,
    /// 他加入的球队，以及目前雇用他的球队（没有时为 0）。
    pub buyer_team: u64,
    pub seller_team: u64,
    /// 游戏执行转会的日期。
    pub move_day: Option<FmDate>,
    /// 是否为租借。
    pub loan: bool,
}

/// 读取游戏已同意、将在约定日期执行的转会和租借（状态为 19 的报价）。
pub(crate) fn agreed_moves(session: &Session) -> Result<Vec<AgreedMove>, MoveError> {
    let Some(t) = session.layout.transfers.as_ref() else {
        return Ok(Vec::new());
    };
    let Some(manager) = find_transfer_manager(session, &t.manager_class) else {
        return Ok(Vec::new());
    };
    let offers =
        PointerList::read_up_to(&session.process, manager + t.offers, MOST_OFFERS)?.ok_or(MoveError::NoTransfers)?;
    let transfer_class = rtti::mangled(&t.offer_class);
    let loan_class = t.loan.as_ref().map(|loan| rtti::mangled(&loan.offer_class));
    let identity = session.layout.player.identity();
    let today = session.game_date();
    let mut shifts: HashMap<u64, u64> = HashMap::new();
    let mut moves: Vec<AgreedMove> = Vec::new();
    for offer in offers.elements(&session.process)? {
        if !is_user_pointer(offer) {
            continue;
        }
        let Ok(state) = session.process.read_bytes(offer + t.offer_state, 1) else {
            continue;
        };
        if state[0] != AGREED {
            continue;
        }
        // 平台能读出类名时，报价必须是转会或租借；读不出类名时，由状态和字段判断。
        if let Some(name) = rtti::class_of(&session.process, &session.plugin, offer)
            && name != transfer_class
            && loan_class.as_ref() != Some(&name)
        {
            continue;
        }
        let Ok(person) = session.process.read_u64(offer + t.offer_person) else {
            continue;
        };
        let Ok(buyer) = session.process.read_u64(offer + t.offer_buyer) else {
            continue;
        };
        // 报价指向球员的身份区块，该区块位于球员对象起始处偏移 `identity` 字节的位置。
        let Some(object) = person.checked_sub(identity).filter(|_| is_user_pointer(person)) else {
            continue;
        };
        if !is_user_pointer(buyer) {
            continue;
        }
        let seller = session.process.read_u64(offer + t.offer_seller).unwrap_or(0);
        let word = session.process.read_u32(offer + t.offer_move_day).unwrap_or(0);
        let move_day = FmDate::from_raw((word & 0xFFFF) as u16, (word >> 16) as u16);
        // 只有当转会日期仍在未来时，报价才算等待执行：游戏会在当天执行（状态 20），
        // 而遗留的已同意旧记录不属于即将发生的转会。
        if let Some(today) = today
            && move_day.is_none_or(|day| day <= today)
        {
            continue;
        }
        let Some(player) =
            read_player(&session.process, &session.layout.player, &session.layout.contract, object, &mut shifts)
                .filter(|player| player.uid != 0)
        else {
            continue;
        };
        let kind = session.process.read_bytes(offer + t.offer_kind, 1).map(|byte| byte[0]).unwrap_or(0);
        let (uid, name) = (player.uid, player.name.clone());
        moves.push(AgreedMove {
            player,
            uid,
            name,
            buyer_team: buyer,
            seller_team: seller,
            move_day,
            loan: kind == LOAN,
        });
    }
    // 同一名球员可能有多条已同意的报价；只保留日期最晚的一条。
    moves.sort_by_key(|moved| (moved.uid, std::cmp::Reverse(moved.move_day)));
    moves.dedup_by_key(|moved| moved.uid);
    Ok(moves)
}

/// 查找转会经理：在目前已读取的版本中，它的静态指针位于训练经理之前固定距离；
/// 读出候选对象后再用类名校验。校验失败就放弃，不再扫描插件。
fn find_transfer_manager(session: &Session, class: &str) -> Option<u64> {
    let (process, plugin) = (&session.process, &session.plugin);
    let expected = rtti::mangled(class);
    let rva = session
        .profile
        .as_ref()
        .and_then(|profile| profile.training_manager)
        .and_then(|rva| rva.checked_sub(TRAINING_TO_TRANSFER))?;
    let manager = process.read_u64(plugin.base + rva).ok()?;
    if !is_user_pointer(manager) {
        return None;
    }
    rtti::class_of(process, plugin, manager).is_some_and(|name| name == expected).then_some(manager)
}
