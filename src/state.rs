//! 页面快照和当前配置。
//!
//! 后台线程每轮用 [`State::publish`] 整块替换快照，HTTP 线程只读；配置在
//! [`State::set_config`] 里更新。日志只保存在快照里，最多保留最近
//! [`LOG_LIMIT`] 行。

use std::path::PathBuf;

use crate::{Config, POSITIONS};
use serde::Serialize;

use crate::Report;
use crate::page;

/// 页面只展示最近这些行日志。
pub const LOG_LIMIT: usize = 200;

/// 快照里的游戏状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StatusView {
    /// `YYYY-MM-DD`；未读档时为 `None`。
    pub game_date: Option<String>,
    /// 读过的存档数；未读档时为 `None`。
    pub loads: Option<u16>,
}

/// 快照里的 Buy 行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BuyView {
    /// 小写位置键。
    pub position: String,
    /// 低于阈值的 EPA 缺口之和。
    pub score: u16,
}

/// 快照里的 Sell 行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SellView {
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 能踢的位置。
    pub positions: Vec<String>,
    /// 一年后的预期 CA。
    pub expected_ca: u16,
    /// 预期 PA。
    pub expected_pa: u16,
}

/// 快照里的增长预览行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PreviewView {
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 能踢的位置。
    pub positions: Vec<String>,
    /// 当前 CA。
    pub current_ability: u16,
    /// 写入后的 CA。
    pub new_ca: u16,
    /// 年龄档上限和 EPA 取小后的最终上限。
    pub ceiling: u16,
    /// 预期 PA。
    pub expected_pa: u16,
    /// 一年后的预期 CA。
    pub expected_ca: u16,
    /// 潜在能力 PA。
    pub potential_ability: u16,
}

/// 快照里的阵容行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LineupView {
    /// 小写位置键。
    pub position: String,
    /// 这个位置里的第几个空位，从 1 开始。
    pub slot: u16,
    /// 球员姓名。
    pub name: String,
    /// 一位小数的年龄。
    pub age: String,
    /// 一年后的预期 CA。
    pub expected_ca: u16,
    /// 预期 PA。
    pub expected_pa: u16,
}

/// `/api/state` 返回的完整快照，字段顺序和旧的 Python 版本一致。
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// 本轮游戏状态；还没读过时为 `None`。
    pub status: Option<StatusView>,
    /// Buy 的 EPA 阈值。
    pub buy_threshold: Option<u16>,
    /// Buy 的位置补强顺序。
    pub buy: Vec<BuyView>,
    /// 出售候选。
    pub sell: Vec<SellView>,
    /// 增长预览，按年龄从小到大。
    pub preview: Vec<PreviewView>,
    /// 阵容表。
    pub lineup: Vec<LineupView>,
    /// 最近日志。
    pub logs: Vec<String>,
}

/// 页面读到的快照、当前配置和日志。
#[derive(Clone, Debug)]
pub struct State {
    config: Config,
    snapshot: Snapshot,
    config_path: PathBuf,
}

impl State {
    /// 用配置和 `fm27.json` 路径创建空快照。
    pub fn new(config: Config, config_path: PathBuf) -> Self {
        Self {
            config,
            snapshot: Snapshot::default(),
            config_path,
        }
    }

    /// 返回当前配置。
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// 返回当前快照。
    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    /// 返回配置文件位置。
    pub fn config_path(&self) -> &PathBuf {
        &self.config_path
    }

    /// 更新配置，下一轮 `publish` 和页面渲染生效。
    pub fn set_config(&mut self, config: Config) {
        self.config = config;
    }

    /// 打印带时间前缀的一行，并放进快照。
    ///
    /// 日志超过 [`LOG_LIMIT`] 时丢掉最旧的行。
    pub fn log(&mut self, message: impl AsRef<str>) {
        let line = format!("{}  {}", now_text(), message.as_ref());
        println!("{line}");
        self.snapshot.logs.push(line);
        if self.snapshot.logs.len() > LOG_LIMIT {
            let extra = self.snapshot.logs.len() - LOG_LIMIT;
            self.snapshot.logs.drain(..extra);
        }
    }

    /// 用本轮结果替换状态、Buy、Sell、预览和阵容，保留日志。
    pub fn publish(&mut self, report: &Report) {
        let mut changes: Vec<_> = report.changes.iter().collect();
        changes.sort_by_key(|change| change.player.age_tenths);
        self.snapshot = Snapshot {
            status: Some(StatusView {
                game_date: report
                    .status
                    .date
                    .map(|date| crate::model::date_text(&date)),
                loads: report.status.loads,
            }),
            buy_threshold: report.buy_threshold,
            buy: report
                .buys
                .iter()
                .map(|entry| BuyView {
                    position: entry.position.to_owned(),
                    score: entry.score,
                })
                .collect(),
            sell: report
                .sells
                .iter()
                .map(|entry| SellView {
                    name: entry.name.to_owned(),
                    age: entry.age.to_owned(),
                    positions: entry.positions.to_vec(),
                    expected_ca: entry.expected_ca,
                    expected_pa: entry.expected_pa,
                })
                .collect(),
            preview: changes
                .into_iter()
                .map(|change| PreviewView {
                    name: change.player.name.to_owned(),
                    age: change.player.age_text(),
                    positions: change.player.positions.to_vec(),
                    current_ability: change.player.current_ability,
                    new_ca: change.new_ca,
                    ceiling: change.player.ceiling,
                    expected_pa: change.player.expected_pa,
                    expected_ca: change.player.expected_ca,
                    potential_ability: change.player.potential_ability,
                })
                .collect(),
            lineup: report
                .lines
                .iter()
                .map(|line| LineupView {
                    position: line.position.to_owned(),
                    slot: line.slot,
                    name: line.name.to_owned(),
                    age: line.age.to_owned(),
                    expected_ca: line.expected_ca,
                    expected_pa: line.expected_pa,
                })
                .collect(),
            logs: self.snapshot.logs.clone(),
        };
    }

    /// 返回 `/api/state` 的 JSON 文本。
    pub fn snapshot_json(&self) -> String {
        serde_json::to_string(&self.snapshot).expect("snapshot should serialize")
    }

    /// 把当前快照和配置渲染成页面。
    pub fn render(&self) -> String {
        page::render(&self.config, &self.snapshot)
    }
}

/// 返回当前位置的 `HH:MM:SS`。
#[cfg(windows)]
fn now_text() -> String {
    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        day_of_week: u16,
        day: u16,
        hour: u16,
        minute: u16,
        second: u16,
        milliseconds: u16,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(lp_system_time: *mut SystemTime);
    }

    let mut time = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: `time` is a live, correctly sized SYSTEMTIME buffer.
    unsafe { GetLocalTime(&mut time) };
    format!("{:02}:{:02}:{:02}", time.hour, time.minute, time.second)
}

/// 非 Windows 平台只保证能编译，不显示本地时间。
#[cfg(not(windows))]
fn now_text() -> String {
    String::new()
}

/// 返回配置文件位置：可执行文件同目录的 `fm27.json`。
pub fn config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("fm27.json")))
        .unwrap_or_else(|| PathBuf::from("fm27.json"))
}

/// 把阵型人数按 [`POSITIONS`] 顺序转成页面表单需要的值。
pub fn formation_counts(config: &Config) -> Vec<(&'static str, u16)> {
    POSITIONS
        .iter()
        .map(|position| {
            (
                *position,
                config.formation().count(position).unwrap_or_default(),
            )
        })
        .collect()
}
