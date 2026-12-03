//! 游戏已同意、尚未执行的转会和租借。
//!
//! 报价列表属于转会经理，其中绝大多数尚未同意。只对已同意的少数报价检查 RTTI 类名，
//! 因为在整个插件中按名称查找类需要很多秒。

use std::collections::HashMap;
use std::sync::Mutex;

use fmlibre_core::{FmDate, PointerList, Session, rtti};
use fmlibre_mem::is_user_pointer;

use crate::player::{self, TeamPlayer};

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
pub(crate) fn agreed_moves(session: &Session) -> Result<Vec<AgreedMove>, String> {
    let Some(t) = session.layout.transfers.as_ref() else {
        return Ok(Vec::new());
    };
    let Some(manager) = transfer_manager(session, &t.manager_class) else {
        return Ok(Vec::new());
    };
    let offers = PointerList::read_up_to(&session.process, manager + t.offers, MOST_OFFERS)
        .map_err(|error| error.to_string())?
        .ok_or("the transfer manager's offers are not a list the editor understands")?;
    let transfer_class = rtti::mangled(&t.offer_class);
    let loan_class = t.loan.as_ref().map(|loan| rtti::mangled(&loan.offer_class));
    let identity = session.layout.player.identity();
    let today = session.game_date();
    let mut shifts: HashMap<u64, u64> = HashMap::new();
    let mut moves: Vec<AgreedMove> = Vec::new();
    for offer in offers.elements(&session.process).map_err(|error| error.to_string())? {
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
        let Some(player) = player::read_player(
            &session.process,
            &session.layout.player,
            &session.layout.contract,
            object,
            &mut shifts,
        )
        .filter(|player| player.uid != 0) else {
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

/// 转会经理缓存：找到它时所属的插件基址，以及经理地址和 vtable；该基址下没找到时记录 `None`。
type KeptManager = Option<(u64, Option<(u64, u64)>)>;

/// 游戏中唯一的转会经理；只要 vtable 仍在就继续使用（读档后游戏会创建新的经理）。
/// 连类都找不到的基址也会记住，避免每次刷新都重复搜索。
fn transfer_manager(session: &Session, class: &str) -> Option<u64> {
    static KEPT: Mutex<KeptManager> = Mutex::new(None);
    let base = session.plugin.base;
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((kept_base, found)) = *kept
        && kept_base == base
    {
        match found {
            Some((manager, vtable)) if session.process.read_u64(manager).ok() == Some(vtable) => {
                return Some(manager);
            }
            None => return None,
            // vtable 变了：游戏创建了新的经理，需要重新查找。
            Some(_) => {}
        }
    }
    let found = find_transfer_manager(session, class)
        .and_then(|manager| session.process.read_u64(manager).ok().map(|vtable| (manager, vtable)));
    *kept = Some((base, found));
    found.map(|(manager, _)| manager)
}

/// 查找转会经理：优先使用目前已读取版本中位于训练经理之前的静态指针；该检查失败时，
/// 再查找该类唯一的对象。
fn find_transfer_manager(session: &Session, class: &str) -> Option<u64> {
    let (process, plugin) = (&session.process, &session.plugin);
    let expected = rtti::mangled(class);
    let before_training = session
        .profile
        .as_ref()
        .and_then(|profile| profile.training_manager)
        .and_then(|rva| rva.checked_sub(TRAINING_TO_TRANSFER));
    if let Some(rva) = before_training
        && let Ok(manager) = process.read_u64(plugin.base + rva)
        && is_user_pointer(manager)
        && rtti::class_of(process, plugin, manager).is_some_and(|name| name == expected)
    {
        return Some(manager);
    }
    let vtables = rtti::vtables(process, plugin, class);
    if vtables.is_empty() {
        return None;
    }
    let objects = rtti::objects(process, plugin, &vtables).ok()?;
    let managers: Vec<u64> = objects.into_values().flatten().collect();
    match managers[..] {
        [one] => Some(one),
        _ => None,
    }
}
