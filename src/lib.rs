//! 工具共用的 FM27 定向读取。
//!
//! 实现放在这里的 `src/`；`tools/` 下只保留参数与输出，业务读取都在这个库里。
//! 只使用上游维护的 layout 与 profile，从游戏自己的指针开始读取，不扫描俱乐部总表、
//! 球员总表或插件内存。

#![cfg(windows)]

mod human;
mod players;
mod read;
mod squad;
mod upstream;

use fmlibre_core::{ArraySource, Session, find_game};
use fmlibre_mem::Process;

pub use human::{Club, human_clubs};
pub use squad::{SquadPlayer, human_team_players};

/// 找到正在运行的 FM27，以只读方式打开并建立读取会话。
pub fn connect() -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    connect_to(pid)
}

/// [`connect`]，但读取指定的进程。
pub fn connect_to(pid: u32) -> Result<Session, String> {
    let process = Process::open_read(pid)
        .map_err(|error| format!("could not open process {pid}: {error}"))?;
    Session::connect(process, ArraySource::ProfileFirst)
        .map_err(|error| format!("could not read the game: {error}"))
}
