//! 工具共用的 FM27 定向读取与少量写入。
//!
//! 实现放在 `crates/fm27-read/src/`；`tools/` 下只保留参数与输出，业务读取都在这个库里。
//! 只使用上游维护的 layout 与 profile，从游戏自己的指针开始读取，不扫描俱乐部总表、
//! 球员总表或插件内存。

#![cfg(windows)]

mod club;
mod human;
mod players;
mod teams;
mod upstream;

use fmlibre_core::{ArraySource, GAME_EXE, find_game};
use fmlibre_mem::{Process, find_processes};

pub use fmlibre_core::Session;

pub use human::{human_team_players, managed_teams};
pub use players::Player;
pub use teams::Team;

/// 一次读取到的游戏状态，供界面显示和读档判断。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameStatus {
    /// `YYYY-MM-DD`；读不到日期时为 `None`。
    pub game_date: Option<String>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub loads: Option<u64>,
    /// 当前会话是否可以写（只改 CA）。
    pub writable: bool,
}

/// 读取当前日期、存档计数和写入权限。
pub fn game_status(session: &Session) -> GameStatus {
    GameStatus {
        game_date: session
            .game_date()
            .map(|date| format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)),
        loads: session.loads(),
        writable: session.process.can_write(),
    }
}

/// 会话打开的游戏进程是否还在运行。
///
/// 游戏退出后旧 `Session` 的进程句柄仍然存在，但所有读取都会失败；
/// 用进程列表确认 PID 是否还在，避免把空日期误当成“游戏正在读档”。
pub fn game_running(session: &Session) -> bool {
    let pid = session.process.pid();
    find_processes(GAME_EXE)
        .map(|entries| entries.iter().any(|entry| entry.pid == pid))
        .unwrap_or(false)
}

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

/// CA、PA 和单次 CA 增量的上限；三者的合法范围都是 `1..=200`。
pub(crate) const ABILITY_MAX: u16 = 200;

/// 年龄上限，单位整年；十分之一年就是 `AGE_MAX * 10`。
pub(crate) const AGE_MAX: u16 = 100;

/// 校验 CA、PA 和单次 CA 增量：必须在 `1..=200`。
pub(crate) fn check_ability(value: u16) -> Result<(), String> {
    if !(1..=ABILITY_MAX).contains(&value) {
        return Err(format!("ability {value} is outside 1..={ABILITY_MAX}"));
    }
    Ok(())
}

/// 校验年龄：`age` 是十分之一年，必须在 `1.0..=100.0`，通过后返回 `u16`。
pub(crate) fn check_age(age: u16) -> Result<u16, String> {
    if !(10..=AGE_MAX * 10).contains(&age) {
        return Err(format!(
            "age {}.{} is outside 1.0..=100.0",
            age / 10,
            age % 10
        ));
    }
    Ok(age)
}

/// 写回 CA：用球员读取时记下的地址和人员区块偏移定位字段，新 CA 不能高于 PA，
/// 写完再读回确认。
///
/// 预览和实际写入通常在同一个界面流程里，间隔很短，所以不再校验 UID、旧 CA 和对象类型。
pub fn write_player_ability(session: &Session, player: &Player, new_ca: u16) -> Result<(), String> {
    if !session.process.can_write() {
        return Err("the game was opened read-only".to_owned());
    }
    check_ability(new_ca)?;
    let (process, p) = (&session.process, &session.layout.player);
    let Some(shift) = player.kind else {
        return Err(format!(
            "player {}: virtual players have no ability fields",
            player.uid
        ));
    };
    let at = |offset| player.address + p.at(offset, shift);
    let potential = read_u16(process, at(p.potential_ability))?;
    if new_ca > potential {
        return Err(format!(
            "player {}: new CA {new_ca} is higher than PA {potential}",
            player.uid
        ));
    }
    let ca_at = at(p.current_ability);
    write_u16(process, ca_at, new_ca)?;
    let after = read_u16(process, ca_at)?;
    if after != new_ca {
        return Err(format!(
            "player {}: wrote CA {new_ca}, read back {after}",
            player.uid
        ));
    }
    Ok(())
}

/// 检查列表：空列表和重复值都报错。
///
/// 只接收 `u64`，俱乐部地址、球队地址和球员 UID 都可以先转成 `u64` 再传入。调用方先把
/// 条目收集完，最后调用一次。
pub(crate) fn duplicate(values: &[u64]) -> Result<(), String> {
    if values.is_empty() {
        return Err("the list is empty".to_owned());
    }
    for (index, value) in values.iter().enumerate() {
        if values[..index].contains(value) {
            return Err(format!("{value:#x} appears more than once"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
