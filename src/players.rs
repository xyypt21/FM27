//! 从一个球员对象地址读取工具需要的字段。
//!
//! 先用 RTTI 类名确认对象是 `db::ACTUAL_PLAYER`，再按 layout 的固定偏移读取人员区块
//! （shift 为 0）：球队名单里是普通球员，不使用为球员兼教练准备的 `0xF8` 偏移。这里
//! 只负责定位字段和解释 PA，读不出或类名不符的对象返回 `None`，由调用方跳过。
//!
//! 上游公开的 `read_players` 要先扫完整球员表，`read_player_details` 又要先有
//! `PlayerSummary`；这两个工具只需要球队名单里的单个对象，所以字段读取留在这里。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{FmDate, Session, read_name_entry};

use crate::read::{read_u16, read_u32, read_u64};

/// 普通球员对象的类名；球员兼教练使用别的类和 `0xF8` 偏移，这里不支持。
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";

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

/// 把 `object` 当作球员读取：先校验 RTTI 类名，再按固定偏移读取字段。
pub(crate) fn read_player(session: &Session, object: u64) -> Option<Player> {
    let (process, p) = (&session.process, &session.layout.player);
    let player_class = mangled(PLAYER_CLASS);
    if class_of(process, &session.plugin, object).as_deref() != Some(player_class.as_str()) {
        return None;
    }
    let at = |offset: u64| object + p.at(offset, 0);
    let uid = read_u32(process, at(p.uid)).ok()?;
    let u16_at = |offset: u64| read_u16(process, at(offset)).ok();
    let u64_at = |offset: u64| read_u64(process, at(offset)).unwrap_or(0);
    let (birth_day, birth_year) = (u16_at(p.date_of_birth)?, u16_at(p.date_of_birth + 2)?);
    let current_ability = u16_at(p.current_ability)?;
    let potential_ability = u16_at(p.potential_ability)?;
    Some(Player {
        uid,
        first_name: read_name_entry(process, u64_at(p.first_name)),
        last_name: read_name_entry(process, u64_at(p.last_name)),
        date_of_birth: FmDate::from_raw(birth_day, birth_year),
        current_ability,
        potential_ability: potential_ability as i16,
    })
}
