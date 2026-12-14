//! `fm27.exe`：启动本地网页端和后台监视。
//!
//! 启动前先用临时目录里的锁文件占住单实例：第二个 `fm27` 拿不到锁时直接退出，
//! 并给出明确原因。锁文件随进程退出自动释放。

use std::fs::{File, TryLockError};
use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::{Arc, RwLock};
use std::thread;

use fm27_app::http::{HOST, PORT, serve};
use fm27_app::state::{State, config_path};
use fm27_app::watch::watch;
use fm27_core::Config;

/// 锁文件名；实际路径由系统临时目录决定。
const LOCK_FILE: &str = "fm27.lock";

/// 尝试占住单实例锁，成功时返回必须一直持有的文件句柄。
///
/// # Errors
///
/// 锁文件打不开、文件锁不可用，或已经有 `fm27` 持有锁时返回错误。
fn acquire() -> Result<File, String> {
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
            Err("another fm27 process is already running; stop it first".to_owned())
        }
        Err(TryLockError::Error(error)) => {
            Err(format!("could not lock {}: {error}", path.display()))
        }
    }
}

fn main() -> ExitCode {
    let lock = match acquire() {
        Ok(lock) => lock,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let path = config_path();
    let config = Config::load(&path);
    let mut state = State::new(config.clone(), path.clone());
    if !path.exists()
        && let Err(error) = config.save(&path)
    {
        state.log(format!("cannot save config: {error}"));
    }
    state.log(format!("config: {}", path.display()));
    let state = Arc::new(RwLock::new(state));

    let listener = match TcpListener::bind((HOST, PORT)) {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("cannot listen on {HOST}:{PORT}: {error}");
            return ExitCode::FAILURE;
        }
    };

    let watcher = Arc::clone(&state);
    thread::spawn(move || watch(watcher));

    println!("fm27: http://{HOST}:{PORT}");
    let result = serve(listener, state);
    drop(lock);
    if let Err(error) = result {
        eprintln!("http server stopped: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
