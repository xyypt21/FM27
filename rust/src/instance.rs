//! 桥进程的单实例锁。
//!
//! 锁文件放在当前用户的临时目录，用操作系统的文件锁占住：第二个桥拿不到锁时直接
//! 返回错误，不连接游戏。文件锁随进程退出自动释放，锁文件本身可以保留，不影响下次
//! 启动。
//!
//! 锁的范围是当前用户的临时目录，所以同一台机器上的不同用户各自可以运行一个桥。

use std::fs::{File, TryLockError};
use std::path::PathBuf;

/// 锁文件名；实际路径由系统临时目录决定。
const LOCK_FILE: &str = "fm27-bridge.lock";

/// 尝试占住单实例锁，成功时返回必须一直持有的文件句柄。
///
/// 句柄被丢弃或进程退出时锁自动释放。锁文件保留下来，下一次启动会重新加锁。
///
/// # Errors
///
/// 锁文件打不开、文件锁不可用，或已经有桥持有锁时返回错误。
pub(crate) fn acquire() -> Result<File, String> {
    let path = lock_path();
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .open(&path)
        .map_err(|error| format!("could not open {}: {error}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(
            "another fm27 process is already using the bridge; stop it first".to_owned(),
        ),
        Err(TryLockError::Error(error)) => Err(format!(
            "could not lock {}: {error}",
            path.display()
        )),
    }
}

/// 返回锁文件在系统临时目录里的完整路径。
fn lock_path() -> PathBuf {
    std::env::temp_dir().join(LOCK_FILE)
}
