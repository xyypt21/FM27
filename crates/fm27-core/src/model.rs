//! 共享数据类型：游戏状态、球员、增长计划和租借方向。
//!
//! 这些结构只保存数据，不读内存、不写文件。`growth` 在读取后给 [`Player`]
//! 补上 `ceiling`、`expected_pa` 和 `expected_ca`，`plan` 再把需要写入的球员
//! 变成 [`CaChange`]。

/// 租借方向。
///
/// `In` 表示当前控制球队从别处租入，`Out` 表示球员被租到别的球队。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loan {
    /// 租入。
    In,
    /// 租出。
    Out,
}

impl Loan {
    /// 返回 JSON 和页面里使用的小写字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }
}

/// 游戏的当前状态，同时用于页面显示和月份比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    /// `YYYY-MM-DD`；读不到日期时为 `None`。
    pub game_date: Option<String>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub loads: Option<i64>,
    /// 从 `game_date` 解析出的年份；格式不对时为 `None`。
    pub year: Option<i32>,
    /// 从 `game_date` 解析出的月份；格式不对时为 `None`。
    pub month: Option<i32>,
}

impl Status {
    /// 用日期字符串和存档计数构造状态，并解析年月。
    ///
    /// 日期必须是三段 `-` 分隔的整数，否则年月保持 `None`，和旧的 Python
    /// 实现一致。
    pub fn new(game_date: Option<String>, loads: Option<i64>) -> Self {
        let (year, month) = match game_date.as_deref() {
            Some(text) => parse_year_month(text),
            None => (None, None),
        };
        Self {
            game_date,
            loads,
            year,
            month,
        }
    }
}

/// 从 `YYYY-MM-DD` 解析年月；任何一段解析失败都返回 `(None, None)`。
fn parse_year_month(text: &str) -> (Option<i32>, Option<i32>) {
    let parts: Vec<&str> = text.split('-').collect();
    if parts.len() != 3 {
        return (None, None);
    }
    match (
        parts[0].parse::<i32>(),
        parts[1].parse::<i32>(),
        parts[2].parse::<i32>(),
    ) {
        (Ok(year), Ok(month), Ok(_day)) => (Some(year), Some(month)),
        _ => (None, None),
    }
}

/// Rust 读出的球员。
///
/// `age` 单位是十分之一年，由读取层按出生日期和游戏日期算好后填入。
/// `ceiling`、`expected_pa` 和 `expected_ca` 由 [`crate::growth::rate`] 填入，
/// 初始为 `0`。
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
    pub age: i32,
    /// 当前能力 CA。
    pub current_ability: i32,
    /// 潜在能力 PA。
    pub potential_ability: i32,
    /// 能踢的位置，按评分从高到低。
    pub positions: Vec<String>,
    /// 租借方向；不是租借时为 `None`。
    pub loan: Option<Loan>,
    /// 年龄档上限和 EPA 取小后的最终上限。
    pub ceiling: i32,
    /// 预期 PA（EPA）。
    pub expected_pa: i32,
    /// 一年后的预期 CA（ECA）。
    pub expected_ca: i32,
}

impl Player {
    /// 创建一名还没有计算上限、EPA 和 ECA 的球员。
    pub fn new(
        uid: u32,
        name: impl Into<String>,
        age: i32,
        current_ability: i32,
        potential_ability: i32,
        positions: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        Self {
            uid,
            name: name.into(),
            address: 0,
            kind: Some(0),
            age,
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
        format!("{}.{}", self.age.div_euclid(10), self.age.rem_euclid(10))
    }

    /// 判断球员是否能踢某个位置。
    pub fn plays(&self, position: &str) -> bool {
        self.positions.iter().any(|candidate| candidate == position)
    }
}

/// 增长计划的一条：把球员的 CA 写到 `new_ca`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaChange {
    /// 球员当前数据，写入时用其中的 `uid`、`address` 和 `kind` 定位。
    pub player: Player,
    /// 写入后的 CA；总大于写入前的 CA。
    pub new_ca: i32,
}
