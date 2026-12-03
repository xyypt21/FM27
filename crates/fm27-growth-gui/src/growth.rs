//! 人类经理旗下球员的每月 CA 增长，以及一次结算会带来哪些变化。
//!
//! 每次游戏内月份变化，都会给人类经理执教的每支球队的每名球员增加 [`GrowthSettings::monthly_gain`] 点 CA，
//! 前提是他比 [`GrowthSettings::max_age`] 年轻，且增长不会超过其年龄上限。上限按 PA 的比例分档：
//! [`CapRule::age70`] 及以前为 70%，[`CapRule::age80`] 及以前为 80%，[`CapRule::age90`] 及以前为 90%，
//! 之后为 PA 本身。规则沿用 FM27 成长工具（`20261118-fm27-tool`），但年龄之间不再线性提高上限。
//!
//! 本模块只保留窗口需要的读写；增长规则本身位于 `fm27-growth-model`，与阵容窗口共享；
//! 定向读取名单的代码位于 `fm27-game-read`（`human_clubs`、`team_objects_at`、`linked_team_addresses`
//! 和 `team_players`），构建在 `fmlibre-core` 的公开 API 之上。它不会扫描职员、俱乐部列表或球员总表。
//!
//! 人类经理的俱乐部来自训练经理的列表，该列表为每位人类经理保存一个对象，并记录其俱乐部。

use std::collections::BTreeSet;

use fm27_game_read::{GameRead, TeamPlayer};
use fm27_growth_model::{Ymd, age_tenths_on, growth_cap, growth_target};
use fmlibre_core::{FmDate, Session};

pub use fm27_growth_model::GrowthSettings;

/// 游戏内月份的可比较编号；见 [`fm27_growth_model::month_key`]。
pub fn month_key(date: FmDate) -> i32 {
    fm27_growth_model::month_key(date.year, date.month)
}

/// 一名球员的计划变化：身份、当前能力，以及结算后的结果。
#[derive(Debug, Clone)]
pub struct GrowthChange {
    pub uid: u32,
    pub name: String,
    /// 根据游戏内日期计算的年龄（年 + 十分之一年）；任一日期未知时为 `None`。
    pub age: Option<f32>,
    pub ca: u16,
    pub new_ca: u16,
    pub pa: i16,
    /// 他当前年龄对应的 CA 上限。
    pub cap: i32,
    /// 读取他对象时的地址，这样结算时无需再次读取整张球员列表。
    pub address: u64,
    pub shift: u64,
}

/// 一次结算会带来的变化，从当前游戏状态读取。
#[derive(Debug, Clone)]
pub struct GrowthPlan {
    pub date: Option<FmDate>,
    /// 受控球队列出的球员数量（每人只计一次），用于状态行。
    pub considered: usize,
    /// 变化列表，按年龄从小到大；年龄未知的排在最后。
    pub changes: Vec<GrowthChange>,
}

/// 为每位人类经理的俱乐部生成计划：读取每支球队的球员，按 UID 去重。仅读取内存。
pub fn plan_growth(session: &Session, settings: &GrowthSettings) -> Result<GrowthPlan, String> {
    settings.validate()?;

    let date = session.game_date();
    let clubs = session.human_clubs()?;

    let mut seen = BTreeSet::new();
    let mut changes = Vec::new();
    for club in &clubs {
        for team in session.team_objects_at(club.address, club.uid).unwrap_or_default() {
            if let Ok(roster) = session.team_players(team) {
                collect_players(&roster, date, settings, &mut seen, &mut changes);
            }
        }
        // 俱乐部的 B 队本身也是俱乐部，会出现在关联球队列表中。
        for team in session.linked_team_addresses(club.address) {
            if let Ok(roster) = session.team_players(team) {
                collect_players(&roster, date, settings, &mut seen, &mut changes);
            }
        }
    }

    changes.sort_by(|a, b| a.age.unwrap_or(f32::MAX).total_cmp(&b.age.unwrap_or(f32::MAX)));
    Ok(GrowthPlan { date, considered: seen.len(), changes })
}

fn collect_players(
    roster: &[TeamPlayer],
    date: Option<FmDate>,
    settings: &GrowthSettings,
    seen: &mut BTreeSet<u32>,
    changes: &mut Vec<GrowthChange>,
) {
    for player in roster {
        if !seen.insert(player.uid) {
            continue;
        }
        let age = match (player.date_of_birth, date) {
            (Some(birth), Some(today)) => age_tenths_on(ymd(birth), ymd(today)),
            _ => None,
        };
        let Some(age) = age else {
            continue;
        };
        let Some(new_ca) = growth_target(player.current_ability, player.potential_ability, f64::from(age), settings)
        else {
            continue;
        };
        changes.push(GrowthChange {
            uid: player.uid,
            name: player.name.clone(),
            age: Some(age),
            ca: player.current_ability,
            new_ca,
            pa: player.potential_ability,
            cap: growth_cap(f64::from(age), player.potential_ability, &settings.cap),
            address: player.address,
            shift: player.shift,
        });
    }
}

/// 写入计划中的新 CA，并逐项校验。返回写入成功和失败的变化。仅在会话允许写入时执行。
/// 每个变化都带有读取时的地址，因此不会重新读取球员列表；自计划生成后已移动或 CA 已变化的球员会被跳过。
pub fn settle(session: &Session, plan: &GrowthPlan) -> Result<(Vec<GrowthChange>, Vec<String>), String> {
    if !session.writes_allowed() {
        return Err("the editor cannot write to this build".to_owned());
    }
    let layout = &session.layout.player;
    let u16_at = |address: u64| {
        session.process.read_bytes(address, 2).ok().map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]]))
    };
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for change in &plan.changes {
        let uid_at = change.address + layout.at(layout.uid, change.shift);
        if session.process.read_u32(uid_at).ok() != Some(change.uid) {
            failed.push(format!("{}: no longer at that address", change.name));
            continue;
        }
        let at = change.address + layout.at(layout.current_ability, change.shift);
        if u16_at(at) != Some(change.ca) {
            failed.push(format!("{}: CA changed since the plan", change.name));
            continue;
        }
        let bytes = change.new_ca.to_le_bytes();
        let written_ok = session.process.write_bytes(at, &bytes).is_ok()
            && session.process.read_bytes(at, 2).is_ok_and(|read| read.as_slice() == bytes);
        if written_ok {
            written.push(change.clone());
        } else {
            failed.push(format!("{}: write failed", change.name));
        }
    }
    Ok((written, failed))
}

fn ymd(date: FmDate) -> Ymd {
    Ymd::new(date.year, date.month, date.day)
}
