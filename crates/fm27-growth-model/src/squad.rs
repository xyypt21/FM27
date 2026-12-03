//! ACA 与 APA、阵型的深度配额、哪些球员填补配额，以及出售规则允许卖掉谁。

use crate::settings::{GrowthSettings, growth_cap};

/// 阵型可以使用的位置键，与游戏保存的写法一致；窗口和设置文本使用大写。
const POSITIONS: [&str; 15] =
    ["GK", "SW", "DL", "DC", "DR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST", "WBL", "WBR"];

/// 入选球员 APA 的底部比例；低于该分位视为该位置深度不足。
const WEAK_APA_SHARE: f64 = 0.2;

/// 门将需要一名替补；其他每个位置按每名首发两名球员再加两名计算。
const GOALKEEPER_DEPTH: usize = 2;

/// 游戏读出的球员，尚未计算 ACA 和 APA。
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub uid: u32,
    pub name: String,
    /// 年龄（年 + 十分之一年）；出生日期或游戏日期未知时为 `None`。
    pub age: Option<f32>,
    pub ca: u16,
    pub pa: i16,
    /// 他能踢的位置，大小写不限；比较时统一转为大写。
    pub positions: Vec<String>,
    /// 他被租借到其他俱乐部，因此不在当前阵容中。
    pub loaned_out: bool,
    /// 俱乐部已将他挂牌出售，因此出售规则无需再列出他。
    pub transfer_listed: bool,
}

/// 已计算好 ACA 和 APA 的候选球员。
#[derive(Debug, Clone, PartialEq)]
pub struct SquadEntry {
    pub uid: u32,
    pub name: String,
    pub age: Option<f32>,
    pub ca: u16,
    pub pa: i16,
    pub positions: Vec<String>,
    pub loaned_out: bool,
    pub transfer_listed: bool,
    pub aca: i32,
    pub apa: i32,
}

/// 阵型中的一个位置：配额、填补该位置的球员，以及缺失情况。
#[derive(Debug, Clone)]
pub struct PositionLine {
    /// 游戏的位置键，大写。
    pub position: String,
    pub quota: usize,
    /// 放在该位置的球员，按 ACA 从高到低。
    pub chosen: Vec<SquadEntry>,
    /// `chosen` 中有多少球员处于阵容 APA 的底部区间。
    pub weak: usize,
    /// 高于底线、能踢该位置的剩余球员；每名弱球员最多一名替补。
    pub covers: Vec<SquadEntry>,
    /// 仍没有替补的弱球员数量。
    pub missing: usize,
    /// 这些未覆盖弱球员低于底线的程度：每人 `floor − APA + 1`，求和；没有缺口时为 0。
    pub gap_score: i32,
}

impl PositionLine {
    pub fn count(&self) -> usize {
        self.chosen.len()
    }

    pub fn highest_apa(&self) -> Option<i32> {
        self.chosen.iter().map(|player| player.apa).max()
    }

    pub fn weakest_apa(&self) -> Option<i32> {
        self.chosen.iter().map(|player| player.apa).min()
    }

    pub fn weakest_aca(&self) -> Option<i32> {
        self.chosen.last().map(|player| player.aca)
    }

    /// 窗口显示的状态：`not used`、`empty`、`NEEDS DEPTH xN`、`covered by …`、`N short` 或 `ok`。
    pub fn status(&self) -> String {
        if self.quota == 0 {
            return "not used".to_owned();
        }
        if self.chosen.is_empty() {
            return "empty".to_owned();
        }
        if self.missing > 0 {
            return format!("NEEDS DEPTH x{}", self.missing);
        }
        if self.weak > 0 && !self.covers.is_empty() {
            return format!("covered by {}", cover_text(&self.covers));
        }
        if self.count() < self.quota {
            return format!("{} short", self.quota - self.count());
        }
        "ok".to_owned()
    }
}

/// 一名球员以及允许出售他的规则。
#[derive(Debug, Clone)]
pub struct Sale {
    pub player: SquadEntry,
    pub reason: String,
}

/// 一次读取后阵容窗口显示的全部内容。
#[derive(Debug, Clone)]
pub struct FilledSquad {
    /// 每个位置的深度配额，按游戏中的顺序；阵型未使用的位置配额为 0。
    pub depth: Vec<(String, usize)>,
    pub floor: Option<i32>,
    pub positions: Vec<PositionLine>,
    /// 没有填入任何配额的球员，按 ACA 从高到低。
    pub unused: Vec<SquadEntry>,
    pub loaned_out: Vec<SquadEntry>,
    pub sell: Vec<Sale>,
    /// 至少填补了一个位置的不同球员数量。
    pub unique: usize,
}

/// 计算完整报告：阵型、阵容、底线、缺口和出售候选。
pub fn build_squad(candidates: &[Candidate], settings: &GrowthSettings) -> Result<FilledSquad, String> {
    settings.validate()?;
    let formation = parse_formation(&settings.formation)?;
    let depth = depth_quotas(&formation)?;
    let entries = prepare(candidates, settings);

    let (loaned_out, available): (Vec<SquadEntry>, Vec<SquadEntry>) =
        entries.into_iter().partition(|player| player.loaned_out);
    let (filled, unused) = fill_squad(available, &depth);

    let members: Vec<&SquadEntry> = filled.iter().flatten().collect();
    let floor = apa_floor(members.iter().map(|player| player.apa));
    let mut positions = Vec::with_capacity(depth.len());
    for (index, (position, quota)) in depth.iter().enumerate() {
        let chosen = filled[index].clone();
        if chosen.is_empty() {
            positions.push(PositionLine {
                position: position.clone(),
                quota: *quota,
                chosen,
                weak: 0,
                covers: Vec::new(),
                missing: 0,
                gap_score: 0,
            });
            continue;
        }
        let weak_apas: Vec<i32> = match floor {
            Some(floor) => chosen.iter().filter(|player| player.apa <= floor).map(|player| player.apa).collect(),
            None => Vec::new(),
        };
        let weak = weak_apas.len();
        let covers = internal_cover(position, &unused, floor, weak);
        let missing = weak.saturating_sub(covers.len());
        let gap_score = gap_score(floor.unwrap_or_default(), &weak_apas, missing);
        positions.push(PositionLine {
            position: position.clone(),
            quota: *quota,
            chosen,
            weak,
            covers,
            missing,
            gap_score,
        });
    }

    let unique = {
        let mut uids: Vec<u32> = members.iter().map(|player| player.uid).collect();
        uids.sort_unstable();
        uids.dedup();
        uids.len()
    };
    let mut sell = sell_candidates(&unused, floor, settings);
    sell.sort_by(|a, b| b.player.age.unwrap_or(0.0).total_cmp(&a.player.age.unwrap_or(0.0)));

    Ok(FilledSquad { depth, floor, positions, unused, loaned_out, sell, unique })
}

/// 解析阵型文本：逗号、分号或换行分隔的 `POSITION COUNT` 对。数量表示首发人数，可以为 0，表示该位置不使用。
/// `=` 可以代替空格。位置键比较时统一转为大写。
pub fn parse_formation(text: &str) -> Result<Vec<(String, u8)>, String> {
    let mut formation = Vec::new();
    for chunk in text.split([',', ';', '\n']) {
        let chunk = chunk.trim();
        if chunk.is_empty() {
            continue;
        }
        let (key, count) = chunk
            .split_once('=')
            .or_else(|| {
                let mut parts = chunk.split_whitespace();
                let key = parts.next()?;
                let count = parts.next()?;
                parts.next().is_none().then_some((key, count))
            })
            .ok_or_else(|| format!("write each position as `GK 1`, not `{chunk}`"))?;
        let key = key.trim().to_uppercase();
        if !POSITIONS.contains(&key.as_str()) {
            return Err(format!("unknown position `{key}`"));
        }
        if formation.iter().any(|(seen, _): &(String, u8)| seen == &key) {
            return Err(format!("`{key}` is named twice"));
        }
        let count: u8 = count.trim().parse().map_err(|_| format!("`{chunk}` needs a whole number of starters"))?;
        formation.push((key, count));
    }
    if formation.is_empty() {
        return Err("the formation is empty".to_owned());
    }
    Ok(formation)
}

/// 按游戏顺序返回每个位置的首发人数；文本未列出的位置为 0。用于逐个位置编辑阵型。
pub fn position_counts(formation: &[(String, u8)]) -> Vec<(String, u8)> {
    POSITIONS
        .iter()
        .map(|position| {
            let count = formation.iter().find(|(key, _)| key == position).map_or(0, |(_, count)| *count);
            ((*position).to_owned(), count)
        })
        .collect()
}

/// 把位置/人数对转换为全部 15 个位置的有序计数，供阵型文件保存。缺失位置为 0；
/// 未知位置视为错误，人数合计必须为 11。
pub fn counts_from_map(counts: impl IntoIterator<Item = (String, u8)>) -> Result<Vec<(String, u8)>, String> {
    let mut ordered = position_counts(&[]);
    for (key, count) in counts {
        let key = key.trim().to_uppercase();
        let Some(slot) = ordered.iter_mut().find(|(position, _)| position == &key) else {
            return Err(format!("unknown position `{key}`"));
        };
        slot.1 = count;
    }
    let starters: u32 = ordered.iter().map(|(_, count)| u32::from(*count)).sum();
    if starters != 11 {
        return Err(format!("the starters must add up to 11, not {starters}"));
    }
    Ok(ordered)
}

/// 按游戏顺序把计数写成阵型文本，省略首发人数为 0 的位置：`GK 1, DC 3, ...`。
pub fn formation_text(counts: &[(String, u8)]) -> String {
    counts
        .iter()
        .filter(|(_, count)| *count > 0)
        .map(|(position, count)| format!("{position} {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// 按游戏顺序返回每个位置的深度配额：门将需要两名球员，其他位置按每名首发两名再加两名计算。
/// 没有首发的位置配额为 0。阵型必须有 11 名首发。
pub fn depth_quotas(formation: &[(String, u8)]) -> Result<Vec<(String, usize)>, String> {
    let starters: u32 = formation.iter().map(|(_, count)| u32::from(*count)).sum();
    if starters != 11 {
        return Err(format!("the formation must have 11 starters, not {starters}"));
    }
    Ok(POSITIONS
        .iter()
        .map(|position| {
            let count = formation.iter().find(|(key, _)| key == position).map_or(0, |(_, count)| usize::from(*count));
            let quota = if count == 0 {
                0
            } else if *position == "GK" {
                GOALKEEPER_DEPTH
            } else {
                count * 2 + 2
            };
            ((*position).to_owned(), quota)
        })
        .collect())
}

/// 球员经过 `years` 年每月增长后的 CA，四舍五入为整数。
pub fn ca_after_years(ca: u16, years: f32, monthly_gain: u16) -> i32 {
    (f64::from(ca) + f64::from(monthly_gain) * 12.0 * f64::from(years)).round() as i32
}

/// 把 CA 预测到 `max_age`，同时受 PA 和 `apa_shortfall_years` 限制：较短的那个预测生效。
pub fn predict_apa(ca: u16, pa: i16, age: Option<f32>, settings: &GrowthSettings) -> i32 {
    let Some(age) = age else {
        return i32::from(ca);
    };
    if age >= f32::from(settings.max_age) {
        return i32::from(ca);
    }
    let to_max_age = ca_after_years(ca, f32::from(settings.max_age) - age, settings.monthly_gain);
    let within_limit = ca_after_years(ca, settings.apa_shortfall_years, settings.monthly_gain);
    i32::from(pa).min(to_max_age).min(within_limit)
}

/// CA 加上 `aca_growth_years` 年的增长，同时受年龄上限和 APA 限制。
pub fn predict_aca(ca: u16, pa: i16, age: Option<f32>, settings: &GrowthSettings) -> i32 {
    let Some(age) = age else {
        return i32::from(ca);
    };
    if age >= f32::from(settings.max_age) {
        return i32::from(ca);
    }
    let cap = growth_cap(f64::from(age), pa, &settings.cap);
    let after_growth = ca_after_years(ca, settings.aca_growth_years, settings.monthly_gain);
    i32::from(ca).max(after_growth.min(cap).min(predict_apa(ca, pa, Some(age), settings)))
}

/// 为每名候选球员计算 ACA 和 APA，先按 ACA 从高到低，再按 APA 从高到低排序。
pub fn prepare(candidates: &[Candidate], settings: &GrowthSettings) -> Vec<SquadEntry> {
    let mut entries: Vec<SquadEntry> = candidates
        .iter()
        .map(|candidate| SquadEntry {
            uid: candidate.uid,
            name: candidate.name.clone(),
            age: candidate.age,
            ca: candidate.ca,
            pa: candidate.pa,
            positions: candidate.positions.iter().map(|position| position.to_uppercase()).collect(),
            loaned_out: candidate.loaned_out,
            transfer_listed: candidate.transfer_listed,
            aca: predict_aca(candidate.ca, candidate.pa, candidate.age, settings),
            apa: predict_apa(candidate.ca, candidate.pa, candidate.age, settings),
        })
        .collect();
    entries.sort_by(|a, b| b.aca.cmp(&a.aca).then(b.apa.cmp(&a.apa)).then(a.uid.cmp(&b.uid)));
    entries
}

/// 从最强的球员开始填满每个配额。一名球员可以填补多个位置。返回按配额顺序排列的各位置入选球员，
/// 以及没有填补任何配额的球员。
fn fill_squad(entries: Vec<SquadEntry>, depth: &[(String, usize)]) -> (Vec<Vec<SquadEntry>>, Vec<SquadEntry>) {
    let mut filled: Vec<Vec<SquadEntry>> = depth.iter().map(|_| Vec::new()).collect();
    let mut unused = Vec::new();
    for entry in entries {
        let mut placed = false;
        for (index, (position, quota)) in depth.iter().enumerate() {
            if !entry.positions.contains(position) || filled[index].len() >= *quota {
                continue;
            }
            filled[index].push(entry.clone());
            placed = true;
        }
        if !placed {
            unused.push(entry);
        }
    }
    (filled, unused)
}

/// 划分底部区间的 APA 底线：最低的 `ceil(share × count)` 个 APA 中的最高值。与底线相同的全部算入。
/// 没有球员时返回 `None`。
fn apa_floor(values: impl IntoIterator<Item = i32>) -> Option<i32> {
    let mut values: Vec<i32> = values.into_iter().collect();
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let slice = (WEAK_APA_SHARE * values.len() as f64).ceil() as usize;
    Some(values[slice.saturating_sub(1)])
}

/// 能踢 `position`、APA 高于底线的剩余球员，按 APA 从高到低，最多 `wanted` 名。
fn internal_cover(position: &str, unused: &[SquadEntry], floor: Option<i32>, wanted: usize) -> Vec<SquadEntry> {
    let Some(floor) = floor else {
        return Vec::new();
    };
    if wanted == 0 {
        return Vec::new();
    }
    let mut covers: Vec<SquadEntry> = unused
        .iter()
        .filter(|player| player.positions.iter().any(|can| can == position) && player.apa > floor)
        .cloned()
        .collect();
    covers.sort_by_key(|player| std::cmp::Reverse(player.apa));
    covers.truncate(wanted);
    covers
}

/// 仍没有替补的弱球员低于底线的程度：每人 `floor − APA + 1`，求和。替补先覆盖最弱的球员，
/// 因此剩下的是相对更强的弱球员。
fn gap_score(floor: i32, weak_apas: &[i32], missing: usize) -> i32 {
    if missing == 0 {
        return 0;
    }
    let mut weak = weak_apas.to_vec();
    weak.sort_unstable(); // 最弱的排在最前
    weak.iter().skip(weak.len().saturating_sub(missing)).map(|apa| floor - apa + 1).sum()
}

/// 出售规则允许的剩余球员及原因：年龄超过 `max_age`，或年龄超过 `sell_age` 且 APA 不高于底线。
/// 年龄未知的球员永远不会被列出。
fn sell_candidates(unused: &[SquadEntry], floor: Option<i32>, settings: &GrowthSettings) -> Vec<Sale> {
    let max_age = f32::from(settings.max_age);
    let sell_age = settings.sell_age();
    unused
        .iter()
        .filter(|player| !player.transfer_listed)
        .filter_map(|player| {
            let age = player.age?;
            let reason = if age > max_age {
                format!("over {max_age} and not in the squad")
            } else if age > sell_age && floor.is_some_and(|floor| player.apa <= floor) {
                format!("over {}, APA {} <= floor {}", number(sell_age), player.apa, floor.unwrap_or_default())
            } else {
                return None;
            };
            Some(Sale { player: player.clone(), reason })
        })
        .collect()
}

/// 去掉小数末尾的 `.0`，让原因显示为 `over 21` 而不是 `over 21.0`。
fn number(value: f32) -> String {
    if value.fract() == 0.0 { format!("{value:.0}") } else { format!("{value}") }
}

fn cover_text(covers: &[SquadEntry]) -> String {
    covers.iter().map(|player| format!("{} (APA {})", player.name, player.apa)).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;
