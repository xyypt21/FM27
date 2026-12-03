//! 成长工具对 FM27 的定向读取。
//!
//! 这些读取与编辑器阵容界面使用的定向读取相同：人类经理执教的俱乐部、俱乐部的球队、关联球队、
//! 球队球员，以及游戏已同意的转会。它们放在这里而不是 `fmlibre-core` 中，以便编辑器 core 与上游保持一致，
//! 并且只使用 core 的公开 API。
//!
//! 每次读取都从游戏自己给出的指针开始（训练经理的经理列表、俱乐部的球队列表），因此不会扫描整张表。
//! 唯一的例外是转会经理：在已读取的版本中，其静态指针位于训练经理之前一个固定距离；如果该检查失败，
//! 再按类名查找一次。

#![cfg(any(windows, target_os = "macos"))]

mod player;
mod pointer;

use std::collections::HashMap;
use std::sync::Mutex;

use fmlibre_core::{ArraySource, FmDate, Manager, Session, find_game, is_name_like, read_fm_string, rtti};
use fmlibre_mem::{Process, is_user_pointer};
use pointer::PointerList;

pub use player::TeamPlayer;

/// 连接正在运行的 FM27：找到游戏进程，以可读写方式打开，然后建立会读取构建 layout 与 profile 的会话。
/// 连接由调用方持有，可在游戏运行期间一直保留。
pub fn connect() -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    let process = Process::open_read_write(pid).map_err(|error| error.to_string())?;
    Session::connect(process, ArraySource::ProfileFirst).map_err(|error| error.to_string())
}

/// 把游戏日期格式化为 `YYYY-MM-DD`，供窗口和日志显示。
pub fn date_text(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// 存档中最多允许列出的经理数量；超过这个数量说明训练经理不是编辑器能理解的对象。
const MOST_MANAGERS: u64 = 64;
/// 成长工具读取单个俱乐部时允许的最大球队数量；实际俱乐部通常只有几支球队。
const MOST_TEAMS: u64 = 16;
/// 转会经理的报价列表最多允许的条目数。
const MOST_OFFERS: u64 = 200_000;
/// 在目前已读取的版本中，转会经理的静态指针位于训练经理之前这个距离。
const TRAINING_TO_TRANSFER: u64 = 0x9C8;
/// 报价已同意、正在等待转会日期时的状态值。
const AGREED: u8 = 19;
/// 租借报价的类型值。
const LOAN: u8 = 1;

/// 俱乐部对象自身记录的俱乐部身份：UID、名称和地址；读取时不经过俱乐部总表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubIdentity {
    pub uid: u32,
    pub name: String,
    pub address: u64,
}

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

/// 成长工具对已连接游戏执行的定向读取。
pub trait GameRead {
    /// 读取位于 `address` 的俱乐部，不经过俱乐部总表；对象不是俱乐部时返回 `None`。
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;

    /// 从训练经理的列表读取人类经理执教的俱乐部，只保留拥有自己球队的俱乐部。仅读取内存。
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;

    /// 读取位于 `club`、UID 为 `uid` 的俱乐部的球队；每支球队都必须指回该俱乐部。
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String>;

    /// 读取该俱乐部运营的其他俱乐部的高级球队（例如 B 队），返回球队地址。
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;

    /// 读取球队名单中的球员，从球员对象直接读取，不经过游戏的球员总表。
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String>;

    /// 读取游戏已同意、将在约定日期执行的转会和租借（状态为 19 的报价）。
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String>;
}

impl GameRead for Session {
    fn club_at(&self, address: u64) -> Option<ClubIdentity> {
        let c = &self.layout.club;
        if !is_user_pointer(address) {
            return None;
        }
        let uid = self.process.read_u32(address + c.uid).ok().filter(|&uid| uid != 0)?;
        let name = read_fm_string(&self.process, self.process.read_u64(address + c.name).ok()?)?;
        is_name_like(&name).then_some(ClubIdentity { uid, name, address })
    }

    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String> {
        let familiarity = self.layout.familiarity.as_ref().ok_or("this build does not place the training manager")?;
        let place = self.manager_place(Manager::Training).ok_or("the training manager was not found")?;
        let process = &self.process;
        let root = process.read_u64(self.plugin.base + place.rva).map_err(|error| error.to_string())?;
        if !is_user_pointer(root) {
            return Err("the training manager's pointer is not one the editor understands".to_owned());
        }
        let first = process.read_u64(root + familiarity.managers).map_err(|error| error.to_string())?;
        let last = process.read_u64(root + familiarity.managers + 8).map_err(|error| error.to_string())?;
        if !is_user_pointer(first) || last < first || last - first > 8 * MOST_MANAGERS {
            return Err("the training manager's list of managers is not one the editor understands".to_owned());
        }
        let mut clubs: Vec<ClubIdentity> = Vec::new();
        for at in (first..last).step_by(8) {
            let Ok(keeper) = process.read_u64(at) else {
                continue;
            };
            if !is_user_pointer(keeper) {
                continue;
            }
            let Ok(address) = process.read_u64(keeper + familiarity.club) else {
                continue;
            };
            let Some(club) = self.club_at(address) else {
                continue;
            };
            if clubs.iter().any(|seen| seen.address == club.address) {
                continue;
            }
            // 俱乐部会列出自己的球队，调用方随后会遍历这些球队。
            if self.team_objects_at(club.address, club.uid).is_ok_and(|teams| !teams.is_empty()) {
                clubs.push(club);
            }
        }
        if clubs.is_empty() && first != last {
            return Err("the training manager's clubs are not ones the editor understands".to_owned());
        }
        Ok(clubs)
    }

    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String> {
        let (c, t) = (&self.layout.club, &self.layout.team);
        let not_a_club = || format!("the object is not the club with UID {uid}");
        if !is_user_pointer(club) || self.process.read_u32(club + c.uid).map_err(|error| error.to_string())? != uid {
            return Err(not_a_club());
        }
        let Some(list) = PointerList::read(&self.process, club + c.teams)? else {
            return Ok(Vec::new());
        };
        if list.len() > MOST_TEAMS {
            return Err(not_a_club());
        }
        let teams = list.elements(&self.process)?;
        for &team in &teams {
            if !is_user_pointer(team)
                || self.process.read_u64(team + t.club).map_err(|error| error.to_string())? != club
            {
                return Err(not_a_club());
            }
        }
        Ok(teams)
    }

    fn linked_team_addresses(&self, club: u64) -> Vec<u64> {
        let (c, t) = (&self.layout.club, &self.layout.team);
        let Some(offset) = c.linked_teams else {
            return Vec::new();
        };
        let Ok(Some(list)) = PointerList::read(&self.process, club + offset) else {
            return Vec::new();
        };
        if list.len() > MOST_TEAMS {
            return Vec::new();
        }
        let Ok(entries) = list.elements(&self.process) else {
            return Vec::new();
        };
        entries
            .into_iter()
            .filter(|&team| {
                if !is_user_pointer(team) {
                    return false;
                }
                let Ok(owner) = self.process.read_u64(team + t.club) else {
                    return false;
                };
                is_user_pointer(owner)
                    && owner != club
                    && self.process.read_u32(owner + c.uid).is_ok_and(|uid| uid != 0)
                    && PointerList::read(&self.process, owner + c.teams).ok().flatten().is_some_and(|own| {
                        own.len() <= MOST_TEAMS && own.elements(&self.process).is_ok_and(|teams| teams.contains(&team))
                    })
            })
            .collect()
    }

    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String> {
        let Some(list) = PointerList::read(&self.process, team + self.layout.team.players)? else {
            return Ok(Vec::new());
        };
        let objects = list.elements(&self.process)?;
        let mut shifts: HashMap<u64, u64> = HashMap::new();
        Ok(objects
            .into_iter()
            .filter_map(|object| {
                player::read_player(&self.process, &self.layout.player, &self.layout.contract, object, &mut shifts)
            })
            .collect())
    }

    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String> {
        let Some(t) = self.layout.transfers.as_ref() else {
            return Ok(Vec::new());
        };
        let Some(manager) = transfer_manager(self, &t.manager_class) else {
            return Ok(Vec::new());
        };
        let offers = PointerList::read_up_to(&self.process, manager + t.offers, MOST_OFFERS)?
            .ok_or("the transfer manager's offers are not a list the editor understands")?;
        // 报价列表属于转会经理，其中绝大多数尚未同意：只对已同意的少数报价检查类名，
        // 因为在整个插件中按名称查找类需要很多秒。
        let transfer_class = rtti::mangled(&t.offer_class);
        let loan_class = t.loan.as_ref().map(|loan| rtti::mangled(&loan.offer_class));
        let identity = self.layout.player.identity();
        let today = self.game_date();
        let mut shifts: HashMap<u64, u64> = HashMap::new();
        let mut moves: Vec<AgreedMove> = Vec::new();
        for offer in offers.elements(&self.process)? {
            if !is_user_pointer(offer) {
                continue;
            }
            let Ok(state) = self.process.read_bytes(offer + t.offer_state, 1) else {
                continue;
            };
            if state[0] != AGREED {
                continue;
            }
            // 平台能读出类名时，报价必须是转会或租借；读不出类名时，由状态和字段判断。
            if let Some(name) = rtti::class_of(&self.process, &self.plugin, offer)
                && name != transfer_class
                && loan_class.as_ref() != Some(&name)
            {
                continue;
            }
            let Ok(person) = self.process.read_u64(offer + t.offer_person) else {
                continue;
            };
            let Ok(buyer) = self.process.read_u64(offer + t.offer_buyer) else {
                continue;
            };
            // 报价指向球员的身份区块，该区块位于球员对象起始处偏移 `identity` 字节的位置。
            let Some(object) = person.checked_sub(identity).filter(|_| is_user_pointer(person)) else {
                continue;
            };
            if !is_user_pointer(buyer) {
                continue;
            }
            let seller = self.process.read_u64(offer + t.offer_seller).unwrap_or(0);
            let word = self.process.read_u32(offer + t.offer_move_day).unwrap_or(0);
            let move_day = FmDate::from_raw((word & 0xFFFF) as u16, (word >> 16) as u16);
            // 只有当转会日期仍在未来时，报价才算等待执行：游戏会在当天执行（状态 20），
            // 而遗留的已同意旧记录不属于即将发生的转会。
            if let Some(today) = today
                && move_day.is_none_or(|day| day <= today)
            {
                continue;
            }
            let Some(player) =
                player::read_player(&self.process, &self.layout.player, &self.layout.contract, object, &mut shifts)
                    .filter(|player| player.uid != 0)
            else {
                continue;
            };
            let kind = self.process.read_bytes(offer + t.offer_kind, 1).map(|byte| byte[0]).unwrap_or(0);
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
