//! 共享数据类型：游戏状态、球员、增长计划、阵容结果和轮询结果。
//!
//! 这些结构只保存数据，不读内存、不写文件。字段全部私有，通过构造函数、访问方法和
//! 受控的更新方法使用，避免调用方拼出字段之间不一致的对象。`growth` 在读取后给
//! [`Player`] 补上 `ceiling`、`expected_pa` 和 `expected_ca`，`plan` 再把需要写入的
//! 球员变成 [`CaChange`]；`lineup` 和 `report` 只负责填充本文件里的结果结构。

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
    /// 游戏内日期；没有日期时为 `None`。
    date: Option<Date>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    loads: Option<i64>,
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

    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub fn loads(&self) -> Option<i64> {
        self.loads
    }

    /// 内部使用的日期；没有日期时为 `None`。
    pub(crate) fn date(&self) -> Option<Date> {
        self.date
    }

    /// 是否读到了日期。
    pub(crate) fn has_date(&self) -> bool {
        self.date.is_some()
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

/// 增长计划的一条：把球员的 CA 写到 `new_ca`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaChange {
    player: Player,
    new_ca: u16,
}

impl CaChange {
    /// 创建一条增长计划。
    pub fn new(player: Player, new_ca: u16) -> Self {
        Self { player, new_ca }
    }

    /// 球员当前数据，写入时用其中的 UID、地址和人员区块偏移定位。
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// 写入后的 CA；总大于写入前的 CA。
    pub fn new_ca(&self) -> u16 {
        self.new_ca
    }
}

/// 阵容表里的一行，对应一个有球员的位置空位。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineupRow {
    position: String,
    slot: u16,
    uid: u32,
    name: String,
    age: String,
    expected_ca: u16,
    expected_pa: u16,
}

impl LineupRow {
    /// 创建阵容表的一行。
    pub fn new(
        position: impl Into<String>,
        slot: u16,
        uid: u32,
        name: impl Into<String>,
        age: impl Into<String>,
        expected_ca: u16,
        expected_pa: u16,
    ) -> Self {
        Self {
            position: position.into(),
            slot,
            uid,
            name: name.into(),
            age: age.into(),
            expected_ca,
            expected_pa,
        }
    }

    /// 小写位置键。
    pub fn position(&self) -> &str {
        &self.position
    }

    /// 这个位置里的第几个空位，从 1 开始。
    pub fn slot(&self) -> u16 {
        self.slot
    }

    /// 球员 UID，用来判断球员是否已经在阵容表里。
    pub fn uid(&self) -> u32 {
        self.uid
    }

    /// 球员姓名。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 一位小数的年龄。
    pub fn age(&self) -> &str {
        &self.age
    }

    /// 一年后的预期 CA（ECA）。
    pub fn expected_ca(&self) -> u16 {
        self.expected_ca
    }

    /// 预期 PA（EPA）。
    pub fn expected_pa(&self) -> u16 {
        self.expected_pa
    }
}

/// Buy 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuyRow {
    position: String,
    score: u16,
}

impl BuyRow {
    /// 创建一个 Buy 行。
    pub fn new(position: impl Into<String>, score: u16) -> Self {
        Self {
            position: position.into(),
            score,
        }
    }

    /// 小写位置键。
    pub fn position(&self) -> &str {
        &self.position
    }

    /// 低于阈值的球员缺口之和，越大越需要补强。
    pub fn score(&self) -> u16 {
        self.score
    }
}

/// Sell 表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SellRow {
    name: String,
    age: String,
    positions: Vec<String>,
    expected_ca: u16,
    expected_pa: u16,
}

impl SellRow {
    /// 创建一个 Sell 行。
    pub fn new(
        name: impl Into<String>,
        age: impl Into<String>,
        positions: Vec<String>,
        expected_ca: u16,
        expected_pa: u16,
    ) -> Self {
        Self {
            name: name.into(),
            age: age.into(),
            positions,
            expected_ca,
            expected_pa,
        }
    }

    /// 球员姓名。
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 一位小数的年龄。
    pub fn age(&self) -> &str {
        &self.age
    }

    /// 能踢的位置。
    pub fn positions(&self) -> &[String] {
        &self.positions
    }

    /// 一年后的预期 CA（ECA）。
    pub fn expected_ca(&self) -> u16 {
        self.expected_ca
    }

    /// 预期 PA（EPA）。
    pub fn expected_pa(&self) -> u16 {
        self.expected_pa
    }
}

/// 一次轮询读到的状态和页面数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    status: Status,
    changes: Vec<CaChange>,
    lines: Vec<LineupRow>,
    buy_threshold: Option<u16>,
    buys: Vec<BuyRow>,
    sells: Vec<SellRow>,
    player_count: usize,
}

impl Report {
    /// 创建一次轮询结果。
    pub(crate) fn new(
        status: Status,
        changes: Vec<CaChange>,
        lines: Vec<LineupRow>,
        buy_threshold: Option<u16>,
        buys: Vec<BuyRow>,
        sells: Vec<SellRow>,
        player_count: usize,
    ) -> Self {
        Self {
            status,
            changes,
            lines,
            buy_threshold,
            buys,
            sells,
            player_count,
        }
    }

    /// 本轮读到的游戏状态。
    pub fn status(&self) -> &Status {
        &self.status
    }

    /// 本月的增长计划。
    pub fn changes(&self) -> &[CaChange] {
        &self.changes
    }

    /// 阵容表行。
    pub fn lines(&self) -> &[LineupRow] {
        &self.lines
    }

    /// Buy 的 EPA 阈值。
    pub fn buy_threshold(&self) -> Option<u16> {
        self.buy_threshold
    }

    /// Buy 的位置补强顺序。
    pub fn buys(&self) -> &[BuyRow] {
        &self.buys
    }

    /// 出售候选。
    pub fn sells(&self) -> &[SellRow] {
        &self.sells
    }

    /// 本轮读到的球员数。
    pub fn player_count(&self) -> usize {
        self.player_count
    }
}
