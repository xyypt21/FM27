//! 从球队名单里的球员对象直接读取。
//!
//! 上游有同名 `pub(crate)` 的 `read_player` / `person_shift`；本文件的差异与去留见
//! `upstream.md`。这里只按公开的 layout 和 RTTI 做定向读取。

use std::collections::HashMap;

use fmlibre_core::{FmDate, PlayerLayout, Session, read_name_entry, rtti};
use fmlibre_mem::is_user_pointer;

/// 普通球员的 RTTI 类名后缀。
const PLAYER_CLASS: &str = "ACTUAL_PLAYER@db@@";
/// 球员兼教练的 RTTI 类名后缀；这类对象的人员区块比普通球员后移。
const PLAYER_COACH_CLASS: &str = "ACTUAL_PLAYER_AND_NON_PLAYER@db@@";

/// 球员对象在游戏里的类型。类型决定人员区块偏移。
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
