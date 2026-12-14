//! 球员数据和数值校验。

use super::{ABILITY_MAX, ABILITY_MIN, AGE_MAX, AGE_MIN};

/// Rust 读出的球员。
///
/// `age_tenths` 单位是十分之一年，由读取层按出生日期和游戏日期算好后填入。
/// `ceiling`、`expected_pa` 和 `expected_ca` 由 [`crate::growth::rate`] 填入，
/// 初始为 `0`。
///
/// 年龄和能力用无符号类型：内存里就是 `u16`，合法范围也非负。增长公式需要更宽的
/// 中间值时在 [`crate::growth`] 内部转成 `i32`，算完再收回 `u16`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// 游戏里的球员 UID。
    pub uid: u32,
    /// 名和姓用空格连接。
    pub name: String,
    /// 球员对象地址；只在当前游戏进程内有效。
    pub address: u64,
    /// 人员区块偏移：`0` 是普通球员，`248` 是球员兼教练，`None` 是灰人。
    pub kind: Option<u64>,
    /// 年龄，单位十分之一年。
    pub age_tenths: u16,
    /// 当前能力 CA。
    pub current_ability: u16,
    /// 潜在能力 PA。
    pub potential_ability: u16,
    /// 能踢的位置，按评分从高到低。
    pub positions: Vec<String>,
    /// 租借方向：`Some("in")` 租入，`Some("out")` 租出，`None` 不是租借。
    pub loan: Option<&'static str>,
    /// 年龄档上限和 EPA 取小后的最终上限。
    pub ceiling: u16,
    /// 预期 PA（EPA）。
    pub expected_pa: u16,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: u16,
}

impl Player {
    /// 返回一位小数的年龄，例如 `"24.5"`。
    ///
    /// 只做整数除法和取模，不四舍五入；`240` 显示为 `"24.0"`。
    pub fn age_text(&self) -> String {
        format!("{}.{}", self.age_tenths / 10, self.age_tenths % 10)
    }

    /// 判断球员是否能踢某个位置。
    pub fn plays(&self, position: &str) -> bool {
        self.positions.iter().any(|candidate| candidate == position)
    }

    /// 判断球员是否被租到别的球队。
    pub fn is_loaned_out(&self) -> bool {
        self.loan == Some("out")
    }

    /// 检查数值字段是否在合法范围。
    ///
    /// 年龄必须在 `1.0..=100.0`，CA 和 PA 必须在 `1..=200`，且 CA 不能高于 PA。
    /// 规则层默认信任输入；这个方法给读取边界和测试使用。
    ///
    /// # Errors
    ///
    /// 年龄、CA 或 PA 越界，或 CA 高于 PA 时返回一条可读说明。
    pub fn validate(&self) -> Result<(), String> {
        let age_min = AGE_MIN * 10;
        let age_max = AGE_MAX * 10;
        if !(age_min..=age_max).contains(&self.age_tenths) {
            return Err(format!(
                "age {} is outside {AGE_MIN}.0..={AGE_MAX}.0",
                self.age_text()
            ));
        }
        for (label, value) in [("CA", self.current_ability), ("PA", self.potential_ability)] {
            if !(ABILITY_MIN..=ABILITY_MAX).contains(&value) {
                return Err(format!(
                    "{label} {value} is outside {ABILITY_MIN}..={ABILITY_MAX}"
                ));
            }
        }
        if self.current_ability > self.potential_ability {
            return Err(format!(
                "CA {} is higher than PA {}",
                self.current_ability, self.potential_ability
            ));
        }
        Ok(())
    }
}
