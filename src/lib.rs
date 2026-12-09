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

/// CA、PA 和单次 CA 增量的上限；三者的合法范围都是 `1..=200`。
pub(crate) const ABILITY_MAX: u16 = 200;

/// 年龄上限，单位整年；十分之一年就是 `AGE_MAX * 10`。
pub(crate) const AGE_MAX: u16 = 100;

/// 校验 CA、PA、`delta` 这类能力值：必须在 `1..=200`。
pub(crate) fn check_ability(value: u16, label: &str) -> Result<(), String> {
    if !(1..=ABILITY_MAX).contains(&value) {
        return Err(format!("{label} {value} is outside 1..={ABILITY_MAX}"));
    }
    Ok(())
}

/// 校验年龄：`age` 是十分之一年，必须在 `1.0..=100.0`，通过后返回 `u16`。
pub(crate) fn check_age(age: i32, label: &str) -> Result<u16, String> {
    if !(10..=i32::from(AGE_MAX) * 10).contains(&age) {
        let sign = if age < 0 { "-" } else { "" };
        return Err(format!(
            "{label} {sign}{}.{} is outside 1.0..=100.0",
            age.abs() / 10,
            age.abs() % 10
        ));
    }
    Ok(age as u16)
}

/// 校验整年年龄：先换算成十分之一年，再走同一个 [`check_age`]。
pub(crate) fn check_age_years(age: u16, label: &str) -> Result<(), String> {
    check_age(i32::from(age) * 10, label).map(|_| ())
}

/// 检查地址列表里有没有重复；第二次出现就报错，不静默去重。
///
/// 只接收地址，调用方先把条目收集完、把地址收集成 `Vec<u64>`，最后调用一次。
/// `owner` 是包含这个列表的俱乐部地址：给出时错误里会带上“哪个俱乐部的列表重复”，
/// 用于俱乐部自己的球队列表和关联球队列表。
pub(crate) fn duplicate(addresses: &[u64], kind: &str, owner: Option<u64>) -> Result<(), String> {
    for (index, address) in addresses.iter().enumerate() {
        if addresses[..index].contains(address) {
            return Err(match owner {
                Some(owner) => format!("club {owner:#x}: {kind} {address:#x} is listed twice"),
                None => format!("{kind} {address:#x} appears more than once"),
            });
        }
    }
    Ok(())
}
