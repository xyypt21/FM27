//! 工具共用的 FM27 定向读取与少量写入。
//!
//! 实现放在这里的 `src/`；`tools/` 下只保留参数与输出，业务读取都在这个库里。
//! 只使用上游维护的 layout 与 profile，从游戏自己的指针开始读取，不扫描俱乐部总表、
//! 球员总表或插件内存。

#![cfg(windows)]

mod boost;
mod human;
mod players;
mod squad;
mod teams;
mod upstream;

use fmlibre_core::{ArraySource, Session, find_game};
use fmlibre_mem::Process;

pub use boost::{AbilityAges, boost_human_team_abilities, validate_boost};
pub use human::{Club, managed_clubs};
pub use players::Player;
pub use squad::human_team_players;
pub use teams::{Team, managed_team_uids};

/// 找到正在运行的 FM27，以只读方式打开并建立读取会话。
pub fn connect() -> Result<Session, String> {
    connect_with(false)
}

/// 找到正在运行的 FM27，以读写方式打开并建立会话。
///
/// 只有需要改游戏内存的工具才用它；其余工具继续用只读的 [`connect`]。
pub fn connect_writable() -> Result<Session, String> {
    connect_with(true)
}

fn connect_with(writable: bool) -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    let process = if writable {
        Process::open_read_write(pid)
    } else {
        Process::open_read(pid)
    }
    .map_err(|error| format!("could not open process {pid}: {error}"))?;
    Session::connect(process, ArraySource::ProfileFirst)
        .map_err(|error| format!("could not read the game: {error}"))
}

/// 读取 2 字节，按小端拼成 `u16`。
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String> {
    let bytes = process
        .read_bytes(at, 2)
        .map_err(|error| format!("could not read {at:#x}: {error}"))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// 读取 4 字节。
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String> {
    process
        .read_u32(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}

/// 读取 8 字节。
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String> {
    process
        .read_u64(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}

/// 写入 2 字节，按小端拆开。
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String> {
    process
        .write_bytes(at, &value.to_le_bytes())
        .map_err(|error| format!("could not write {at:#x}: {error}"))
}

/// 带对象地址的条目。俱乐部和球队都实现它，共用同一套重复检测。
pub(crate) trait Addressed {
    fn address(&self) -> u64;
}

impl Addressed for human::Club {
    fn address(&self) -> u64 {
        self.address
    }
}

impl Addressed for teams::Team {
    fn address(&self) -> u64 {
        self.address
    }
}

/// 检查列表里有没有重复地址；同一地址出现两次就报错，不静默去重。
///
/// 调用方先把条目全部 `push` 进来，最后调用一次。
/// `owner` 是包含这个列表的俱乐部地址：给出时错误里会带上“哪个俱乐部的列表重复”，
/// 用于俱乐部自己的球队列表和关联球队列表。
pub(crate) fn check_duplicates<T: Addressed>(
    items: &[T],
    kind: &str,
    owner: Option<u64>,
) -> Result<(), String> {
    for (index, item) in items.iter().enumerate() {
        let address = item.address();
        if items[..index].iter().any(|seen| seen.address() == address) {
            return Err(match owner {
                Some(owner) => format!("club {owner:#x}: {kind} {address:#x} is listed twice"),
                None => format!("{kind} {address:#x} appears more than once"),
            });
        }
    }
    Ok(())
}
