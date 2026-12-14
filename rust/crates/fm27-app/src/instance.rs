//! 纯 Rust 网页端的单实例锁。
//!
//! 锁文件放在当前用户的临时目录，用操作系统的文件锁占住：第二个 `fm27-rs` 拿不到锁
//! 时直接返回错误。文件锁随进程退出自动释放，锁文件本身保留不影响下次启动。
//!
//! 这层锁和端口绑定互为补充：锁负责给出明确原因，端口负责挡住其他占用 8765 的程序。

use std::fs::{File, TryLockError};

/// 锁文件名；实际路径由系统临时目录决定。
const LOCK_FILE: &str = "fm27-rs.lock";

/// 尝试占住单实例锁，成功时返回必须一直持有的文件句柄。
///
/// 句柄被丢弃或进程退出时锁自动释放。锁文件保留下来，下一次启动会重新加锁。
///
/// # Errors
///
/// 锁文件打不开、文件锁不可用，或已经有 `fm27-rs` 持有锁时返回错误。
pub fn acquire() -> Result<File, String> {
    let path = std::env::temp_dir().join(LOCK_FILE);
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|error| format!("could not open {}: {error}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => {
            Err("another fm27-rs process is already running; stop it first".to_owned())
        }
        Err(TryLockError::Error(error)) => {
            Err(format!("could not lock {}: {error}", path.display()))
        }
    }
}
