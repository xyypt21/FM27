//! 游戏连接、状态和底层内存读写。
//!
//! 读取只沿游戏自己的指针进行，不扫描俱乐部总表、球员总表或插件内存。
//! 会话由 `fm27-bridge.exe` 持有，命令行只通过 JSON 桥调用。

use fmlibre_core::{ArraySource, Session, find_game};
use fmlibre_mem::Process;

/// 一次读取到的游戏状态，供桥返回给命令行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameStatus {
    /// `YYYY-MM-DD`；读不到日期时为 `None`。
    pub(crate) game_date: Option<String>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub(crate) loads: Option<u64>,
}

/// 读取当前日期和存档计数。
pub(crate) fn game_status(session: &Session) -> GameStatus {
    GameStatus {
        game_date: session
            .game_date()
            .map(|date| format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)),
        loads: session.loads(),
    }
}

/// 找到正在运行的 FM27，以只读方式打开并建立读取会话。
pub(crate) fn connect() -> Result<Session, String> {
    connect_with(false)
}

/// 找到正在运行的 FM27，以读写方式打开并建立会话。
pub(crate) fn connect_writable() -> Result<Session, String> {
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
