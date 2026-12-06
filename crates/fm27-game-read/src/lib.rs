//! 成长工具对 FM27 的定向读取，构建在 `fmlibre-core` 的公开 API 之上。
//!
//! 只使用上游维护的 layout 与 profile，不扫描俱乐部总表、球员总表或插件内存。
//! 每次读取都从游戏自己给出的指针开始（训练经理的经理列表、俱乐部的球队列表），
//! 球员从球队名单里的对象直接读取。已同意的转会来自转会经理的报价列表。

#![cfg(any(windows, target_os = "macos"))]

mod clubs;
mod names;
mod players;
mod pointer_list;
mod squad;
mod transfer;

use fmlibre_core::{ArraySource, FmDate, MoveError, Session, find_game};
use fmlibre_mem::Process;

pub use clubs::ClubIdentity;
pub use players::TeamPlayer;
pub use transfer::AgreedMove;

/// 成长工具需要的定向读取；由 [`Session`] 实现，窗口需要先 `use` 这个 trait。
pub trait GameRead {
    /// 读取位于 `address` 的俱乐部，不经过俱乐部总表。
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;
    /// 人类经理执教的俱乐部，只保留拥有自己球队的俱乐部。
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;
    /// 该俱乐部运营的其他俱乐部的高级球队（例如 B 队），返回球队地址。
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;
    /// 读取位于 `club`、UID 为 `uid` 的俱乐部的球队。
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, MoveError>;
    /// 读取球队名单中的球员，不经过球员总表。
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, MoveError>;
    /// 游戏已同意、将在之后某天执行的转会和租借。
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, MoveError>;
}

impl GameRead for Session {
    fn club_at(&self, address: u64) -> Option<ClubIdentity> {
        clubs::club_at(self, address)
    }

    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String> {
        clubs::human_clubs(self)
    }

    fn linked_team_addresses(&self, club: u64) -> Vec<u64> {
        squad::linked_team_addresses(self, club)
    }

    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, MoveError> {
        squad::team_objects_at(self, club, uid)
    }

    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, MoveError> {
        squad::team_players(self, team)
    }

    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, MoveError> {
        transfer::agreed_moves(self)
    }
}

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
