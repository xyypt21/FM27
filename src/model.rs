//! 共享数据类型：游戏状态、球员、增长计划、阵容结果和轮询结果。
//!
//! 这些结构只保存数据，不读内存、不写文件。`growth` 在读取后给 [`Player`]
//! 补上 `ceiling`、`expected_pa` 和 `expected_ca`，`plan` 再把需要写入的球员
//! 变成 [`CaChange`]；`lineup` 和 `report` 只负责填充本文件里的结果结构。

/// CA、PA 和单次 CA 增量的下限。
pub const ABILITY_MIN: u16 = 1;

/// CA、PA 和单次 CA 增量的上限。
pub const ABILITY_MAX: u16 = 200;

/// 年龄下限，单位整年。
pub const AGE_MIN: u16 = 1;

/// 年龄上限，单位整年。
pub const AGE_MAX: u16 = 100;

/// 游戏内日期，只在 [`Status`] 内部使用。
///
/// 字段和上游 `FmDate` 一样：年份 `u16`，月和日 `u8`。月份比较在
/// [`crate::monitor`] 里转成 `i32` 再相减，日期倒退时不会无符号下溢。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Date {
    /// 年份。
    pub(crate) year: u16,
    /// 月份，`1..=12`。
    pub(crate) month: u8,
    /// 日，`1..=31`。
    pub(crate) day: u8,
}

impl std::fmt::Display for Date {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

/// 游戏的当前状态，同时用于页面显示和月份比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// 游戏内日期；没有日期时为 `None`。外部只能通过构造函数和 [`Status::date_text`] 使用。
    pub(crate) date: Option<Date>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub loads: Option<i64>,
}

impl Status {
    /// 用完整日期和存档计数创建状态。
    pub fn loaded(year: u16, month: u8, day: u8, loads: Option<i64>) -> Self {
        Self {
            date: Some(Date { year, month, day }),
            loads,
        }
    }

    /// 创建没有日期的状态。
    pub fn unloaded(loads: Option<i64>) -> Self {
        Self { date: None, loads }
    }

    /// 返回 `YYYY-MM-DD`；没有日期时返回 `None`。
    pub fn date_text(&self) -> Option<String> {
        self.date.map(|date| date.to_string())
    }
}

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
    /// 创建一名还没有计算上限、EPA 和 ECA 的球员。
    pub fn new(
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

/// 增长计划的一条：把球员的 CA 写到 `new_ca`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaChange {
    /// 球员当前数据，写入时用其中的 `uid`、`address` 和 `kind` 定位。
    pub player: Player,
    /// 写入后的 CA；总大于写入前的 CA。
    pub new_ca: u16,
}

/// 阵容表里的一行，对应一个有球员的位置空位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineupRow {
    /// 小写位置键。
    pub position: String,
    /// 这个位置里的第几个空位，从 1 开始。
    pub slot: u16,
    /// 球员 UID，用来判断球员是否已经在阵容表里。
    pub uid: u32,
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: u16,
    /// 预期 PA（EPA）。
    pub expected_pa: u16,
}

/// Buy 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyRow {
    /// 小写位置键。
    pub position: String,
    /// 低于阈值的球员缺口之和，越大越需要补强。
    pub score: u16,
}

/// Sell 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellRow {
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 能踢的位置。
    pub positions: Vec<String>,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: u16,
    /// 预期 PA（EPA）。
    pub expected_pa: u16,
}

/// 一次轮询读到的状态和页面数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// 本轮读到的游戏状态。
    pub status: Status,
    /// 本月的增长计划。
    pub changes: Vec<CaChange>,
    /// 阵容表行。
    pub lines: Vec<LineupRow>,
    /// Buy 的 EPA 阈值。
    pub buy_threshold: Option<u16>,
    /// Buy 的位置补强顺序。
    pub buys: Vec<BuyRow>,
    /// 出售候选。
    pub sells: Vec<SellRow>,
    /// 本轮读到的球员数。
    pub player_count: usize,
}
