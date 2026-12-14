//! 后台监视：连接游戏，定期刷新页面快照。
//!
//! M3 只读取状态和球员并发布预览，不判断月份、不写 CA；写入由 M4 的控制器负责。
//! 游戏未启动或未读档时服务继续运行，恢复后自动重新连接。

use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use fm27_core::is_loaded;
use fm27_game::Game;

use crate::report::Report;
use crate::state::State;

/// 轮询间隔，和 Python 版本的 `POLL_INTERVAL_MS` 一致。
pub const POLL_INTERVAL: Duration = Duration::from_secs(10);

/// 后台循环；每次读取成功都用新结果替换快照。
pub fn watch(state: Arc<RwLock<State>>) {
    let mut game: Option<Game> = None;
    let mut connect_error = false;
    loop {
        if game.is_none() {
            match Game::connect() {
                Ok(connected) => {
                    state
                        .write()
                        .expect("state lock")
                        .log("connected to the game read-only");
                    game = Some(connected);
                    connect_error = false;
                }
                Err(error) => {
                    if !connect_error {
                        state
                            .write()
                            .expect("state lock")
                            .log(format!("cannot connect: {error}"));
                        connect_error = true;
                    }
                }
            }
        }
        if let Some(current) = game.as_ref() {
            let status = current.status();
            if !is_loaded(&status) {
                state
                    .write()
                    .expect("state lock")
                    .publish(&Report::empty(status));
            } else {
                match current.players() {
                    Ok(players) => {
                        let config = state.read().expect("state lock").config().clone();
                        let report = Report::from_players(status, &players, &config);
                        state.write().expect("state lock").publish(&report);
                    }
                    Err(error) => {
                        state
                            .write()
                            .expect("state lock")
                            .log(format!("could not read the squad: {error}"));
                        state
                            .write()
                            .expect("state lock")
                            .publish(&Report::empty(status));
                        game = None;
                    }
                }
            }
        }
        thread::sleep(POLL_INTERVAL);
    }
}
