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
    uid: u32,
    name: String,
    address: u64,
    kind: Option<u64>,
    age_tenths: u16,
    current_ability: u16,
    potential_ability: u16,
    positions: Vec<String>,
    loan: Option<&'static str>,
    ceiling: u16,
    expected_pa: u16,
    expected_ca: u16,
}

impl Player {
    /// 创建一名还没有计算上限、EPA 和 ECA 的球员，并校验年龄、CA 和 PA。
    ///
    /// 读取层和正常构造都应该用这个入口；测试需要故意构造越界值时用
    /// [`Player::new_unchecked`]。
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
        let player = Self::new_unchecked(
            uid,
            name,
            age_tenths,
            current_ability,
            potential_ability,
            positions,
        );
        player.validate()?;
        Ok(player)
    }

    /// 创建球员但不校验数值，只给测试和已知合法的调用方使用。
    pub fn new_unchecked(
        uid: u32,
        name: impl Into<String>,
        age_tenths: u16,
        current_ability: u16,
        potential_ability: u16,
        positions: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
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
        }
    }

    /// 游戏里的球员 UID。
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// 名和姓用空格连接。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 球员对象地址；只在当前游戏进程内有效。
    pub fn address(&self) -> u64 {
        self.address
    }

    /// 人员区块偏移：`0` 是普通球员，`248` 是球员兼教练，`None` 是灰人。
    pub fn kind(&self) -> Option<u64> {
        self.kind
    }

    /// 年龄，单位十分之一年。
    pub fn age_tenths(&self) -> u16 {
        self.age_tenths
    }

    /// 当前能力 CA。
    pub fn current_ability(&self) -> u16 {
        self.current_ability
    }

    /// 潜在能力 PA。
    pub fn potential_ability(&self) -> u16 {
        self.potential_ability
    }

    /// 能踢的位置，按评分从高到低。
    pub fn positions(&self) -> &[String] {
        &self.positions
    }

    /// 租借方向：`Some("in")` 租入，`Some("out")` 租出，`None` 不是租借。
    pub fn loan(&self) -> Option<&'static str> {
        self.loan
    }

    /// 年龄档上限和 EPA 取小后的最终上限。
    pub fn ceiling(&self) -> u16 {
        self.ceiling
    }

    /// 预期 PA（EPA）。
    pub fn expected_pa(&self) -> u16 {
        self.expected_pa
    }

    /// 一年后的预期 CA（ECA）。
    pub fn expected_ca(&self) -> u16 {
        self.expected_ca
    }

    /// 填入球员对象地址和人员区块偏移；只由读取层调用。
    pub fn set_identity(&mut self, address: u64, kind: Option<u64>) {
        self.address = address;
        self.kind = kind;
    }

    /// 设置租借方向；只由读取层和测试调用。
    pub fn set_loan(&mut self, loan: Option<&'static str>) {
        self.loan = loan;
    }

    /// 填入增长预测；只由 [`crate::growth::rate`] 调用。
    pub fn set_projection(&mut self, ceiling: u16, expected_pa: u16, expected_ca: u16) {
        self.ceiling = ceiling;
        self.expected_pa = expected_pa;
        self.expected_ca = expected_ca;
    }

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
