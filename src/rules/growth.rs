//! 增长规则：按年龄档和 PA 比例计算每月增加的 CA。
//!
//! 年龄档是 `(growth_age, ninety_age, eighty_age, seventy_age)`，单位是整岁。
//! 球员的 `age` 单位是十分之一年，所以比较时统一乘以 10。
//!
//! | 年龄 | 年龄档上限 |
//! | --- | --- |
//! | `age < seventy_age` | PA 的 70% |
//! | `seventy_age <= age < eighty_age` | PA 的 80% |
//! | `eighty_age <= age < ninety_age` | PA 的 90% |
//! | `ninety_age <= age < growth_age` | PA |
//! | `age >= growth_age` | 不修改 |
//!
//! 年龄档上限再和 EPA 取小；EPA 最多向前看 3 年，ECA 表示一年后的预期 CA。
//! 所有计算都是整数，和旧的 Python 实现一致。

use crate::model::{CaChange, Player, forecast_values};

pub use crate::model::{Ages, ECA_WINDOW_YEARS, EPA_HORIZON_YEARS};

/// 一次算出最终上限、EPA 和 ECA。
///
/// 兼容入口：正常调用走 [`Player::forecast`]，这里保留原来的自由函数形式。
///
/// # Returns
///
/// `(ceiling, expected_pa, expected_ca)`；`ceiling` 已经和 EPA 取小。到达或超过
/// `growth_age` 时三个值都等于 `current`，表示不修改。
pub fn forecast(age: i32, current: i32, potential: i32, delta: i32, ages: Ages) -> (i32, i32, i32) {
    forecast_values(age, current, potential, delta, ages)
}

/// 按当前参数给每名球员补上上限、EPA 和 ECA。
///
/// 每名球员只计算一次，后续的计划和阵容表直接读结果。
pub fn rate(players: &[Player], delta: i32, ages: Ages) -> Vec<Player> {
    players
        .iter()
        .map(|player| player.rated(delta, ages))
        .collect()
}

/// 计算会改哪些球员、改到多少，不写入。
///
/// 输入应经过 [`rate`]；CA 增加 `delta` 且不超过上限，只保留 `new_ca` 大于当前
/// CA 的条目，顺序与输入相同。
pub fn plan(players: &[Player], delta: i32) -> Vec<CaChange> {
    players
        .iter()
        .filter_map(|player| {
            let new_ca = i32::from(player.current_ability) + delta;
            let new_ca = u16::try_from(new_ca).unwrap_or(0).min(player.ceiling);
            (new_ca > player.current_ability).then(|| CaChange {
                player: player.clone(),
                new_ca,
            })
        })
        .collect()
}
