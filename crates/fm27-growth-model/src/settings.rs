//! 增长设置与写入 CA 的规则：分档年龄上限、一次结算增加多少 CA，以及球员何时因年龄或接近 PA 而停止增长。

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// 阵容窗口启动时使用的默认阵型：按用户书写方式给出 11 名首发，使用游戏的位置键。
pub const DEFAULT_FORMATION: &str = "GK 1, WBL 1, WBR 1, DC 3, MC 2, AML 1, AMR 1, ST 1";

/// 分档年龄上限：`age70` 及以前为 PA 的 70%，`age80` 及以前为 80%，`age90` 及以前为 90%，之后为 PA 本身。
/// 每个年龄是所在档的最后一年，再多十分之一年就进入下一档。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CapRule {
    /// 处于 70% PA 档的最后年龄（含该年龄）。
    pub age70: u16,
    /// 处于 80% PA 档的最后年龄。
    pub age80: u16,
    /// 处于 90% PA 档的最后年龄。
    pub age90: u16,
}

impl Default for CapRule {
    fn default() -> Self {
        Self { age70: 18, age80: 20, age90: 22 }
    }
}

/// 一次结算做什么、遵循哪个年龄上限，以及阵容窗口显示哪些预测值。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrowthSettings {
    /// 每个游戏内月份增加的 CA。
    pub monthly_gain: u16,
    /// 达到或超过此年龄后不再增长。
    pub max_age: u16,
    /// 无论 `max_age` 多大，APA 最多预测多少年的增长。
    pub apa_shortfall_years: f32,
    /// ACA 当前显示多少年的增长。
    pub aca_growth_years: f32,
    pub cap: CapRule,
    /// 出售规则使用的年龄分界；`None` 时使用 [`GrowthSettings::max_age`]。
    pub sell_age: Option<u16>,
    /// 阵容窗口使用的阵型，每个位置一个 `POSITION COUNT` 对；数量为 0 表示该位置不使用。
    ///
    /// 只在运行时传给阵容计算；磁盘上由 `formation.json` 保存，不写入 `settings.json`。
    /// 旧版本的设置文件可能仍有该字段，读取时用它做一次性迁移，之后不再写回。
    #[serde(default = "default_formation", skip_serializing)]
    pub formation: String,
}

fn default_formation() -> String {
    DEFAULT_FORMATION.to_owned()
}

impl Default for GrowthSettings {
    fn default() -> Self {
        Self {
            monthly_gain: 2,
            max_age: 23,
            apa_shortfall_years: 2.0,
            aca_growth_years: 0.5,
            cap: CapRule::default(),
            sell_age: None,
            formation: DEFAULT_FORMATION.to_owned(),
        }
    }
}

impl GrowthSettings {
    /// 弱球员出售规则的年龄分界：设置了 `sell_age` 就用它，否则用旧的 `max_age - apa_shortfall_years`。
    pub fn sell_age(&self) -> f32 {
        self.sell_age.map_or_else(|| f32::from(self.max_age) - self.apa_shortfall_years, f32::from)
    }

    /// 校验工具能接受的设置：增长量为正、年龄上限合理、增长年限为正。
    pub fn validate(&self) -> Result<(), String> {
        if self.monthly_gain == 0 {
            return Err("monthly_gain must be a positive integer".to_owned());
        }
        let cap = &self.cap;
        if !(cap.age70 < cap.age80 && cap.age80 < cap.age90) {
            return Err("cap must have age70 < age80 < age90".to_owned());
        }
        for (name, years) in
            [("apa_shortfall_years", self.apa_shortfall_years), ("aca_growth_years", self.aca_growth_years)]
        {
            if !years.is_finite() || years <= 0.0 {
                return Err(format!("{name} must be a positive number"));
            }
        }
        Ok(())
    }
}

/// 游戏内月份的可比较编号，例如 2026 年 7 月为 2026 × 12 + 7。
pub fn month_key(year: u16, month: u8) -> i32 {
    i32::from(year) * 12 + i32::from(month)
}

/// 该年龄对应的 CA 上限：`age70` 及以前为 PA 的 70%，`age80` 及以前为 80%，`age90` 及以前为 90%，之后为 PA 本身。
pub fn growth_cap(age: f64, pa: i16, cap: &CapRule) -> i32 {
    let ratio = if age <= f64::from(cap.age70) {
        0.7
    } else if age <= f64::from(cap.age80) {
        0.8
    } else if age <= f64::from(cap.age90) {
        0.9
    } else {
        1.0
    };
    (f64::from(pa) * ratio).round().clamp(0.0, f64::from(pa)) as i32
}

/// 一次结算后的 CA；不增长时返回 `None`：已达到或超过 `max_age`、已达到上限，
/// 或能力值不是真实球员记录（FM 会把 PA 保存为带负数的范围）。
pub fn growth_target(ca: u16, pa: i16, age: f64, settings: &GrowthSettings) -> Option<u16> {
    if !(1..=200).contains(&i32::from(ca)) || pa <= 0 || pa > 200 {
        return None;
    }
    if i32::from(ca) > i32::from(pa) || age >= f64::from(settings.max_age) {
        return None;
    }
    let cap = growth_cap(age, pa, &settings.cap);
    let new_ca = i32::from(ca) + i32::from(settings.monthly_gain);
    (new_ca <= cap).then_some(new_ca as u16)
}

/// 设置文件的位置：`%APPDATA%` 下；没有该环境变量时放在工作目录旁。
pub fn settings_path() -> PathBuf {
    match std::env::var_os("APPDATA") {
        Some(dir) => PathBuf::from(dir).join("fm27-growth").join("settings.json"),
        None => PathBuf::from("fm27-growth-settings.json"),
    }
}

/// 读取磁盘上的设置；文件缺失或无法读取时使用默认值。
///
/// 旧版本把阵型写在 `settings.json` 的 `formation` 字段里。这里做一次性迁移：
/// 如果 `formation.json` 还不存在，先把旧阵型写进去；然后重写设置文件，去掉该字段。
pub fn load_settings() -> GrowthSettings {
    let Ok(text) = std::fs::read_to_string(settings_path()) else {
        return GrowthSettings::default();
    };
    let Ok(settings) = serde_json::from_str::<GrowthSettings>(&text) else {
        return GrowthSettings::default();
    };
    if text.contains("\"formation\"") {
        if load_formation().is_none()
            && let Ok(formation) = crate::squad::parse_formation(&settings.formation)
        {
            let _ = save_formation(&crate::squad::position_counts(&formation));
        }
        save_settings(&settings);
    }
    settings
}

/// 写入设置，需要时创建目录。
pub fn save_settings(settings: &GrowthSettings) {
    let path = settings_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(path, text);
    }
}

/// 重新读取设置文件，用 `edit` 修改后写回。两个窗口共用一个文件，
/// 因此每个窗口只保存自己负责的字段，保留另一个窗口写入的内容。
pub fn update_settings(edit: impl FnOnce(&mut GrowthSettings)) {
    let mut settings = load_settings();
    edit(&mut settings);
    save_settings(&settings);
}

/// 阵容窗口保存阵型的位置：与设置文件同目录。
pub fn formation_path() -> PathBuf {
    settings_path().with_file_name("formation.json")
}

/// 读取阵型文件中的全部 15 个位置；文件缺失或不是合法阵型时返回 `None`。
pub fn load_formation() -> Option<Vec<(String, u8)>> {
    let text = std::fs::read_to_string(formation_path()).ok()?;
    let counts: BTreeMap<String, u8> = serde_json::from_str(&text).ok()?;
    crate::squad::counts_from_map(counts).ok()
}

/// 写入全部 15 个位置（包括 0），需要时创建目录。
pub fn save_formation(counts: &[(String, u8)]) -> Result<(), String> {
    let path = formation_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    }
    let map: BTreeMap<&str, u8> = counts.iter().map(|(position, count)| (position.as_str(), *count)).collect();
    let text = serde_json::to_string_pretty(&map).map_err(|error| error.to_string())?;
    std::fs::write(path, text).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
