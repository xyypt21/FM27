//! 增长参数、阵型、默认值和 `fm27.json` 读写。
//!
//! 参数校验集中在这里：`delta` 和四个年龄档由 [`Config::new`] 检查，阵型由
//! [`Formation`] 的构造函数检查。配置缺失或损坏时 [`Config::load`] 返回默认值，
//! 和旧的 Python 实现一致。

use std::fmt;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::growth::Ages;

/// 阵型总人数。
pub const FORMATION_TOTAL: u16 = 11;

/// 配置缺失或损坏时使用的默认 `delta`。
pub const DEFAULT_DELTA: i32 = 1;

/// 默认年龄档，顺序是 `(growth_age, ninety_age, eighty_age, seventy_age)`。
pub const DEFAULT_AGES: Ages = (24, 22, 20, 18);

/// 位置键的固定顺序，页面表单和 `fm27.json` 都按它输出。
pub const POSITIONS: [&str; 15] = [
    "gk", "sw", "dl", "dc", "dr", "dm", "ml", "mc", "mr", "aml", "amc", "amr", "st", "wbl", "wbr",
];

/// 位置总数。
pub const POSITION_COUNT: usize = POSITIONS.len();
/// 增长参数的取值范围。
pub const ABILITY_MIN: i32 = 1;
/// 增长参数的取值范围。
pub const ABILITY_MAX: i32 = 200;
/// 年龄档的取值范围。
pub const AGE_MIN: i32 = 1;
/// 年龄档的取值范围。
pub const AGE_MAX: i32 = 100;

/// 默认阵型：3 DC、1 DL、1 DR、2 MC、1 AML、1 AMR、1 ST、1 GK，共 11 人。
pub const DEFAULT_FORMATION: Formation = Formation::from_counts([
    1, // gk
    0, // sw
    1, // dl
    3, // dc
    1, // dr
    0, // dm
    0, // ml
    2, // mc
    0, // mr
    1, // aml
    0, // amc
    1, // amr
    1, // st
    0, // wbl
    0, // wbr
]);

/// 参数校验失败。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigError(String);

impl ConfigError {
    /// 用一条说明创建错误。
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }

    /// 返回错误说明。
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for ConfigError {}

/// 位置和人数。所有人数之和必须等于 [`FORMATION_TOTAL`]。
///
/// 内部按 [`POSITIONS`] 的固定顺序保存，位置顺序与输入顺序无关，所以页面、
/// 阵容表和各处输出总是稳定的。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Formation {
    counts: [u16; POSITION_COUNT],
}

impl Formation {
    /// 直接用一个完整的人数数组构造，不加校验，只给常量使用。
    const fn from_counts(counts: [u16; POSITION_COUNT]) -> Self {
        Self { counts }
    }

    /// 用 `(位置, 人数)` 列表构造并校验。
    ///
    /// 位置大小写不敏感，未知位置、重复位置、负数或总人数不是 11 都返回错误。
    pub fn from_pairs<I, S>(pairs: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = (S, i32)>,
        S: AsRef<str>,
    {
        let mut counts = [0u16; POSITION_COUNT];
        let mut seen = [false; POSITION_COUNT];
        for (position, count) in pairs {
            let name = position.as_ref().to_lowercase();
            let index = position_index(&name)?;
            if seen[index] {
                return Err(ConfigError::new(format!(
                    "duplicate formation position {name:?}"
                )));
            }
            seen[index] = true;
            if count < 0 {
                return Err(ConfigError::new(format!(
                    "formation count for {name} is negative"
                )));
            }
            counts[index] = u16::try_from(count).map_err(|_| {
                ConfigError::new(format!("formation count for {name} is too large"))
            })?;
        }
        Self::from_array(counts)
    }

    /// 用 JSON 对象构造，缺失的位置按 0 处理。
    pub fn from_json(value: &Value) -> Result<Self, ConfigError> {
        let object = value
            .as_object()
            .ok_or_else(|| ConfigError::new("formation must be an object"))?;
        let mut counts = [0u16; POSITION_COUNT];
        for (position, raw) in object {
            let index = position_index(position)?;
            let count = raw.as_u64().ok_or_else(|| {
                ConfigError::new(format!(
                    "formation count for {position} must be a non-negative integer"
                ))
            })?;
            counts[index] = u16::try_from(count).map_err(|_| {
                ConfigError::new(format!("formation count for {position} is too large"))
            })?;
        }
        Self::from_array(counts)
    }

    fn from_array(counts: [u16; POSITION_COUNT]) -> Result<Self, ConfigError> {
        let total: u32 = counts.iter().map(|count| u32::from(*count)).sum();
        if total != u32::from(FORMATION_TOTAL) {
            return Err(ConfigError::new(format!(
                "formation must add up to {FORMATION_TOTAL}, got {total}"
            )));
        }
        Ok(Self { counts })
    }

    /// 返回按 [`POSITIONS`] 顺序排列的人数。
    pub fn counts(&self) -> &[u16; POSITION_COUNT] {
        &self.counts
    }

    /// 返回某个位置的人数；位置不认识时返回 `None`。
    pub fn count(&self, position: &str) -> Option<u16> {
        position_index(position)
            .ok()
            .map(|index| self.counts[index])
    }

    /// 按 [`POSITIONS`] 顺序遍历位置和人数，包括人数为 0 的位置。
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, u16)> + '_ {
        POSITIONS.into_iter().zip(self.counts.iter().copied())
    }

    /// 转成 JSON 对象，包含全部 15 个位置。
    pub fn to_json(&self) -> Value {
        let mut object = Map::new();
        for (position, count) in self.iter() {
            object.insert(position.to_owned(), json!(count));
        }
        Value::Object(object)
    }
}

impl Default for Formation {
    fn default() -> Self {
        DEFAULT_FORMATION
    }
}

/// 把位置名转成 [`POSITIONS`] 里的下标，大小写不敏感。
fn position_index(position: &str) -> Result<usize, ConfigError> {
    let lower = position.to_lowercase();
    POSITIONS
        .iter()
        .position(|candidate| *candidate == lower)
        .ok_or_else(|| ConfigError::new(format!("unknown formation position {position:?}")))
}

/// 增长参数和阵型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    delta: i32,
    ages: Ages,
    formation: Formation,
}

impl Config {
    /// 创建配置并校验参数。
    ///
    /// # Errors
    ///
    /// `delta` 不在 `1..=200`、年龄档不在 `1..=100`、不满足
    /// `seventy_age <= eighty_age <= ninety_age <= growth_age`，或阵型不合法时
    /// 返回错误。
    pub fn new(delta: i32, ages: Ages, formation: Formation) -> Result<Self, ConfigError> {
        validate_boost(delta, ages)?;
        Ok(Self {
            delta,
            ages,
            formation,
        })
    }

    /// 返回每月增加的 CA。
    pub fn delta(&self) -> i32 {
        self.delta
    }

    /// 返回四个年龄档。
    pub fn ages(&self) -> Ages {
        self.ages
    }

    /// 返回阵型。
    pub fn formation(&self) -> &Formation {
        &self.formation
    }

    /// 从 JSON 文本构造并校验。
    ///
    /// # Errors
    ///
    /// JSON 不合法、缺少增长字段、字段类型不对或参数越界时返回错误。
    pub fn from_json_str(text: &str) -> Result<Self, ConfigError> {
        let value: Value = serde_json::from_str(text)
            .map_err(|error| ConfigError::new(format!("invalid JSON: {error}")))?;
        Self::from_json(&value)
    }

    /// 从 JSON 对象构造并校验。
    ///
    /// `formation` 缺失时使用默认阵型，缺少的位置按 0 处理。
    pub fn from_json(value: &Value) -> Result<Self, ConfigError> {
        let object = value
            .as_object()
            .ok_or_else(|| ConfigError::new("config must be an object"))?;
        let delta = required_int(object, "delta")?;
        let growth_age = required_int(object, "growth_age")?;
        let ninety_age = required_int(object, "ninety_age")?;
        let eighty_age = required_int(object, "eighty_age")?;
        let seventy_age = required_int(object, "seventy_age")?;
        let formation = match object.get("formation") {
            None | Some(Value::Null) => DEFAULT_FORMATION,
            Some(raw) => Formation::from_json(raw)?,
        };
        Self::new(
            delta,
            (growth_age, ninety_age, eighty_age, seventy_age),
            formation,
        )
    }

    /// 返回 `fm27.json` 使用的 JSON 对象。
    pub fn to_json(&self) -> Value {
        let growth_age = self.ages.0;
        let ninety_age = self.ages.1;
        let eighty_age = self.ages.2;
        let seventy_age = self.ages.3;
        json!({
            "delta": self.delta,
            "growth_age": growth_age,
            "ninety_age": ninety_age,
            "eighty_age": eighty_age,
            "seventy_age": seventy_age,
            "formation": self.formation.to_json(),
        })
    }

    /// 读取配置文件；文件缺失或内容不合法时返回默认值。
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| Self::from_json_str(&text).ok())
            .unwrap_or_default()
    }

    /// 把配置写成缩进 2 空格的 JSON 文件。
    ///
    /// # Errors
    ///
    /// 目录创建或写入失败时返回错误。
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut text = serde_json::to_string_pretty(&self.to_json())
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        text.push('\n');
        fs::write(path, text)
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            delta: DEFAULT_DELTA,
            ages: DEFAULT_AGES,
            formation: DEFAULT_FORMATION,
        }
    }
}

/// 校验 `delta` 和四个年龄档。
///
/// # Errors
///
/// `delta` 不在 `1..=200`、任一档不在 `1..=100`，或不满足
/// `seventy_age <= eighty_age <= ninety_age <= growth_age` 时返回错误。
pub fn validate_boost(delta: i32, ages: Ages) -> Result<(), ConfigError> {
    let (growth_age, ninety_age, eighty_age, seventy_age) = ages;
    if !(ABILITY_MIN..=ABILITY_MAX).contains(&delta) {
        return Err(ConfigError::new(format!(
            "{delta} is outside {ABILITY_MIN}..={ABILITY_MAX}"
        )));
    }
    for value in [growth_age, ninety_age, eighty_age, seventy_age] {
        if !(AGE_MIN..=AGE_MAX).contains(&value) {
            return Err(ConfigError::new(format!(
                "{value} is outside {AGE_MIN}..={AGE_MAX}"
            )));
        }
    }
    if !(seventy_age <= eighty_age && eighty_age <= ninety_age && ninety_age <= growth_age) {
        return Err(ConfigError::new(format!(
            "age limits must satisfy seventy <= eighty <= ninety <= growth, got \
             {seventy_age}/{eighty_age}/{ninety_age}/{growth_age}"
        )));
    }
    Ok(())
}

/// 取 JSON 对象里的整数字段。
fn required_int(object: &Map<String, Value>, key: &str) -> Result<i32, ConfigError> {
    let value = object
        .get(key)
        .ok_or_else(|| ConfigError::new(format!("missing field {key:?}")))?;
    let number = value
        .as_i64()
        .ok_or_else(|| ConfigError::new(format!("field {key:?} must be an integer")))?;
    i32::try_from(number).map_err(|_| ConfigError::new(format!("field {key:?} is too large")))
}
