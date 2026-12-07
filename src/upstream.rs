//! 上游留在 crate 内部、这里必须重写的实现。
//!
//! 这些代码与上游 `fmlibre-core` 的私有实现同名或功能重合：上游标成 `pub(crate)`，
//! 下游调不到，只能按公开的 layout 和 RTTI 重写需要的那一小部分。
//!
//! 只放“与上游私有实现对应”的代码；俱乐部指针链、球队名单整理这类本仓库自己的组合
//! 逻辑留在上一级。差异、维护检查和去留见 `upstream.md`。

use std::collections::HashMap;

use fmlibre_core::{FmDate, PlayerLayout, Session, read_name_entry, rtti};
use fmlibre_mem::{Process, is_user_pointer};

/// 读取的最长列表；没有哪支球队的名单接近这个数。
const LONGEST_LIST: u64 = 2_000;

/// 一块游戏自己的指针数组：起点和终点，都是地址。
///
/// 上游在 `transfer.rs` 里有同名 `pub(crate)` 实现，同时服务于读取和写回。这里只保留
/// 读取需要的一小部分。
#[derive(Debug, Clone, Copy)]
pub(crate) struct PointerList {
    begin: u64,
    end: u64,
}

impl PointerList {
    /// 头部在 `header` 的列表；头部不是能理解的列表时返回 `None`。
    pub(crate) fn read(process: &Process, header: u64) -> Result<Option<Self>, String> {
        Self::read_up_to(process, header, LONGEST_LIST)
    }

    /// [`PointerList::read`]，但最多允许 `longest` 个条目。
    pub(crate) fn read_up_to(
        process: &Process,
        header: u64,
        longest: u64,
    ) -> Result<Option<Self>, String> {
        let bytes = process
            .read_bytes(header, 24)
            .map_err(|error| format!("could not read the list at {header:#x}: {error}"))?;
        let word =
            |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().expect("8 bytes"));
        let (begin, end, capacity) = (word(0), word(1), word(2));
        let sane = is_user_pointer(begin)
            && begin <= end
            && end <= capacity
            && (end - begin).is_multiple_of(8)
            && (capacity - begin).is_multiple_of(8)
            && capacity - begin <= 8 * longest;
        Ok(sane.then_some(Self { begin, end }))
    }

    /// 列表里的条目数。
    pub(crate) fn len(&self) -> u64 {
        (self.end - self.begin) / 8
    }

    /// 读出现在列表里的所有指针。
    pub(crate) fn elements(&self, process: &Process) -> Result<Vec<u64>, String> {
        if self.end == self.begin {
            return Ok(Vec::new());
        }
        let bytes = process
            .read_bytes(self.begin, (self.end - self.begin) as usize)
            .map_err(|error| format!("could not read the list at {:#x}: {error}", self.begin))?;
        Ok(bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|word| u64::from_le_bytes(*word))
            .collect())
    }
}

/// 普通球员的 RTTI 类名后缀。
const PLAYER_CLASS: &str = "ACTUAL_PLAYER@db@@";
/// 球员兼教练的 RTTI 类名后缀；这类对象的人员区块比普通球员后移。
const PLAYER_COACH_CLASS: &str = "ACTUAL_PLAYER_AND_NON_PLAYER@db@@";

/// 球员对象在游戏里的类型。类型决定人员区块偏移。
///
/// 上游的 `person_shift` 用姓名解码得分在候选偏移里挑一个；这里改用类名决定类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayerType {
    Player,
    PlayerCoach,
}

impl PlayerType {
    /// 该类型对象的人员区块偏移；本版 layout 没有对应候选时返回 `None`。
    fn shift(self, layout: &PlayerLayout) -> Option<u64> {
        match self {
            Self::Player => Some(0),
            Self::PlayerCoach => layout
                .person_block_shifts
                .iter()
                .copied()
                .find(|&shift| shift != 0),
        }
    }
}

/// 名单里读出的球员；只包含这个工具需要的字段。
#[derive(Debug, Clone)]
pub(crate) struct Player {
    pub uid: u32,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub date_of_birth: Option<FmDate>,
    pub current_ability: u16,
    pub potential_ability: i16,
}

/// 把 `object` 当作球员读取，并按对象 vtable 缓存类名解析出的类型。
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    types: &mut HashMap<u64, Option<PlayerType>>,
    warn: &mut dyn FnMut(String),
) -> Option<Player> {
    let (process, p) = (&session.process, &session.layout.player);
    if !is_user_pointer(object) {
        warn(format!("player object {object:#x}: not a user pointer"));
        return None;
    }
    let class = match process.read_u64(object) {
        Ok(class) => class,
        Err(error) => {
            warn(format!(
                "player object {object:#x}: could not read the vtable: {error}"
            ));
            return None;
        }
    };
    let player_type = match *types
        .entry(class)
        .or_insert_with(|| player_type_for_class(session, object))
    {
        Some(player_type) => player_type,
        None => {
            warn(format!(
                "player object {object:#x}: not a known player class"
            ));
            return None;
        }
    };
    let Some(shift) = player_type.shift(p) else {
        warn(format!(
            "player object {object:#x}: no person block shift for {player_type:?}"
        ));
        return None;
    };
    let at = |offset: u64| object + p.at(offset, shift);
    let uid = match process.read_u32(at(p.uid)) {
        Ok(uid) if uid != 0 => uid,
        Ok(_) => {
            warn(format!("player object {object:#x}: UID is zero"));
            return None;
        }
        Err(error) => {
            warn(format!(
                "player object {object:#x}: could not read the UID: {error}"
            ));
            return None;
        }
    };
    let u16_at = |offset: u64| {
        process
            .read_bytes(at(offset), 2)
            .ok()
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    let u64_at = |offset: u64| process.read_u64(at(offset)).unwrap_or(0);
    let (Some(birth_day), Some(birth_year)) =
        (u16_at(p.date_of_birth), u16_at(p.date_of_birth + 2))
    else {
        warn(format!("player {uid}: could not read the date of birth"));
        return None;
    };
    let Some(current_ability) = u16_at(p.current_ability) else {
        warn(format!("player {uid}: could not read the current ability"));
        return None;
    };
    let Some(potential_ability) = u16_at(p.potential_ability) else {
        warn(format!(
            "player {uid}: could not read the potential ability"
        ));
        return None;
    };
    Some(Player {
        uid,
        first_name: read_name_entry(process, u64_at(p.first_name)),
        last_name: read_name_entry(process, u64_at(p.last_name)),
        date_of_birth: FmDate::from_raw(birth_day, birth_year),
        current_ability,
        potential_ability: potential_ability as i16,
    })
}

/// 把 RTTI 类名解析成球员类型；未知类返回 `None`。
fn player_type_of(class: &str) -> Option<PlayerType> {
    if class.ends_with(PLAYER_COACH_CLASS) {
        Some(PlayerType::PlayerCoach)
    } else if class.ends_with(PLAYER_CLASS) {
        Some(PlayerType::Player)
    } else {
        None
    }
}

/// 读取对象类名并解析成球员类型；未知类或 layout 没有对应偏移时返回 `None`。
fn player_type_for_class(session: &Session, object: u64) -> Option<PlayerType> {
    let class = rtti::class_of(&session.process, &session.plugin, object)?;
    player_type_of(&class).filter(|player_type| player_type.shift(&session.layout.player).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_known_player_classes() {
        assert_eq!(
            player_type_of(".?AVACTUAL_PLAYER@db@@"),
            Some(PlayerType::Player)
        );
        assert_eq!(
            player_type_of(".?AVACTUAL_PLAYER_AND_NON_PLAYER@db@@"),
            Some(PlayerType::PlayerCoach)
        );
        assert_eq!(player_type_of(".?AVACTUAL_NON_PLAYER@db@@"), None);
    }
}
