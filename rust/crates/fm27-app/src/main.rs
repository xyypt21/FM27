//! `fm27-rs.exe`：启动本地网页端和后台监视。

use std::net::TcpListener;
use std::process::ExitCode;
use std::sync::{Arc, RwLock};
use std::thread;

use fm27_app::http::{HOST, PORT, serve};
use fm27_app::state::{State, config_path};
use fm27_app::watch::watch;
use fm27_core::Config;

fn main() -> ExitCode {
    let lock = match fm27_app::acquire() {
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

    println!("fm27-rs: http://{HOST}:{PORT}");
    let result = serve(listener, state);
    drop(lock);
    if let Err(error) = result {
        eprintln!("http server stopped: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
