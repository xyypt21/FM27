//! 球员数据和数值校验。

pub const ABILITY_MIN: u16 = 1;
pub const ABILITY_MAX: u16 = 200;
pub const AGE_MIN: u16 = 1;
pub const AGE_MAX: u16 = 100;

/// 租借方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loan {
    /// 租入。
    In,
    /// 租出。
    Out,
}

/// Rust 读出的球员。
///
/// `age_tenths` 单位是十分之一年，由读取层按出生日期和游戏日期算好后填入。
/// `ceiling`、`expected_pa` 和 `expected_ca` 由增长计算填入，初始为 `0`。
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
    /// 租借方向；`None` 表示没有租借。
    pub loan: Option<Loan>,
    /// 年龄档上限和 EPA 取小后的最终上限。
    pub ceiling: u16,
    /// 预期 PA（EPA）。
    pub expected_pa: u16,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: u16,
}

impl Player {
    /// 创建一名球员并校验年龄、CA 和 PA。
    ///
    /// 地址、人员区块偏移、租借状态和增长结果先留默认值，读取层按需再填。
    /// 需要故意构造越界值的测试可以直接用结构体字面量。
    ///
    /// # Errors
    ///
    /// 年龄不在 `1.0..=100.0`、CA/PA 不在 `1..=200`，或 CA 高于 PA 时返回错误。
    pub fn new(
        uid: u32,
        name: impl Into<String>,
        age_tenths: u16,
        current_ability: u16,
        potential_ability: u16,
        positions: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<Self, String> {
        let player = Self {
            uid,
            name: name.into(),
            address: 0,
            kind: Some(0),
            age_tenths,
            current_ability,
            potential_ability,
            positions: positions.into_iter().map(Into::into).collect(),
            loan: None,
            ceiling: 0,
            expected_pa: 0,
            expected_ca: 0,
        };
        player.check()?;
        Ok(player)
    }

    /// 返回一位小数的年龄，例如 `"24.5"`。
    ///
    /// 只做整数除法和取模，不四舍五入。
    pub fn age_text(&self) -> String {
        format!("{}.{}", self.age_tenths / 10, self.age_tenths % 10)
    }

    /// 判断球员是否能踢某个位置。
    pub fn plays(&self, position: &str) -> bool {
        self.positions.iter().any(|candidate| candidate == position)
    }

    /// 判断球员是否被租到别的球队。
    pub fn is_loaned_out(&self) -> bool {
        self.loan == Some(Loan::Out)
    }

    /// 检查年龄、CA 和 PA 是否在合法范围。
    fn check(&self) -> Result<(), String> {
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
