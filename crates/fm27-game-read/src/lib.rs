//! 成长工具对 FM27 的定向读取。
//!
//! 读取逻辑在本地维护的 `fmlibre-core` 分支的 `growth` 模块里：人类经理执教的俱乐部、
//! 俱乐部的球队、关联球队、球队球员，以及游戏已同意的转会，都与布局偏移放在一起。
//! 这里只保留连接、日期格式化和窗口使用的 [`GameRead`] 接口，公开类型直接复用 core。
//!
//! 每次读取都从游戏自己给出的指针开始（训练经理的经理列表、俱乐部的球队列表），
//! 因此不会扫描整张表。

#![cfg(any(windows, target_os = "macos"))]

use fmlibre_core::growth;
use fmlibre_core::{ArraySource, FmDate, Session, find_game};
use fmlibre_mem::Process;

pub use fmlibre_core::growth::{AgreedMove, ClubIdentity, TeamPlayer};

/// 连接正在运行的 FM27：找到游戏进程，以可读写方式打开，然后建立会读取构建 layout 与 profile 的会话。
/// 连接由调用方持有，可在游戏运行期间一直保留。
pub fn connect() -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    let process = Process::open_read_write(pid).map_err(|error| error.to_string())?;
    Session::connect(process, ArraySource::ProfileFirst).map_err(|error| error.to_string())
}

/// 把游戏日期格式化为 `YYYY-MM-DD`，供窗口和日志显示。
pub fn date_text(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}

/// 成长工具对已连接游戏执行的定向读取。
pub trait GameRead {
    /// 读取位于 `address` 的俱乐部，不经过俱乐部总表；对象不是俱乐部时返回 `None`。
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;

    /// 从训练经理的列表读取人类经理执教的俱乐部，只保留拥有自己球队的俱乐部。仅读取内存。
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;

    /// 读取位于 `club`、UID 为 `uid` 的俱乐部的球队；每支球队都必须指回该俱乐部。
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String>;

    /// 读取该俱乐部运营的其他俱乐部的高级球队（例如 B 队），返回球队地址。
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;

    /// 读取球队名单中的球员，从球员对象直接读取，不经过游戏的球员总表。
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String>;

    /// 读取游戏已同意、将在约定日期执行的转会和租借（状态为 19 的报价）。
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String>;
}

impl GameRead for Session {
    fn club_at(&self, address: u64) -> Option<ClubIdentity> {
        growth::club_at(self, address)
    }

    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String> {
        growth::human_clubs(self)
    }

    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String> {
        growth::team_objects_at(self, club, uid)
    }

    fn linked_team_addresses(&self, club: u64) -> Vec<u64> {
        growth::linked_team_addresses(self, club)
    }

    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String> {
        growth::team_players(self, team)
    }

    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String> {
        growth::agreed_moves(self)
    }
}
