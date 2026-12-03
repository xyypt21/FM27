//! 成长工具对 FM27 的定向读取。
//!
//! 读取逻辑在本地维护的 `fmlibre-core` 分支里，与布局偏移放在一起：俱乐部在 `clubs`，
//! 球队与名单在 `squad`，球员在 `players`，已同意的转会与租借在 `transfer`。这里只保留
//! 连接、日期格式化，并重新导出窗口使用的类型。
//!
//! 每次读取都从游戏自己给出的指针开始（训练经理的经理列表、俱乐部的球队列表），
//! 因此不会扫描整张表。

#![cfg(any(windows, target_os = "macos"))]

use fmlibre_core::{ArraySource, FmDate, Session, find_game};
use fmlibre_mem::Process;

pub use fmlibre_core::{AgreedMove, ClubIdentity, TeamPlayer};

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
