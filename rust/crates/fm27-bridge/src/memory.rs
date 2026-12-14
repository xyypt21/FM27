//! 定宽内存读写。
//!
//! 读取只封装上游的 `Process` 接口，不判断字段含义；宽度由调用方按字段决定。
//! 用 4 字节读指针会截断，用 8 字节读 UID 会把后面的字段一起读进来。写回只写
//! 2 字节，避免碰到相邻字段。
//!
//! 错误信息统一带上绝对地址，方便定位是哪个字段读取或写入失败。

use fmlibre_mem::Process;

/// 读取 2 字节，按小端拼成 `u16`。
///
/// 上游只提供按字节读取，所以拼接放在这里。
///
/// # Errors
///
/// 地址不可读或读取越界时返回带绝对地址的错误。
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String> {
    let bytes = process
        .read_bytes(at, 2)
        .map_err(|error| format!("could not read {at:#x}: {error}"))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

/// 读取 4 字节。
///
/// 用于 UID 这类固定宽度字段；不要用来读指针。
///
/// # Errors
///
/// 地址不可读或读取越界时返回带绝对地址的错误。
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String> {
    process
        .read_u32(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}

/// 读取 8 字节。
///
/// 用于对象地址和指针；不要用来读 UID。
///
/// # Errors
///
/// 地址不可读或读取越界时返回带绝对地址的错误。
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String> {
    process
        .read_u64(at)
        .map_err(|error| format!("could not read {at:#x}: {error}"))
}

/// 写入 2 字节，按小端拆开。
///
/// 只给 CA 写入使用。
///
/// # Errors
///
/// 进程没有写权限、地址不可写或写入越界时返回带绝对地址的错误。调用方还必须保证
/// 这次写入不会碰到相邻字段。
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String> {
    process
        .write_bytes(at, &value.to_le_bytes())
        .map_err(|error| format!("could not write {at:#x}: {error}"))
}
