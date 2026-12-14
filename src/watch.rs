//! 后台监视：连接游戏，按月份刷新页面快照并在换月时写入 CA。
//!
//! 每 [`POLL_INTERVAL`] 读取一次状态和球员，交给 [`Controller`] 判断动作：未读档时
//! 等待，第一次读档时记录基线，换档时重置基线，月份前进时写入增长计划。
//!
//! 写入使用临时的读写会话，整批写完后重新建立只读会话。任一条 CA 写入失败和旧的
//! Python 实现一样视为致命错误：记录日志后退出进程。连接和名单读取失败只记录一次，
//! 下一轮自动重试。

use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use crate::session::Game;
use crate::{CaChange, Status, is_loaded};

use crate::Report;
use crate::controller::{Action, Controller};
use crate::state::State;

/// 轮询间隔，和 Python 版本的 `POLL_INTERVAL_MS` 一致。
pub const POLL_INTERVAL: Duration = Duration::from_secs(10);

/// 后台循环；每次读取成功都用新结果替换快照。
pub fn watch(state: Arc<RwLock<State>>) {
    let mut game: Option<Game> = None;
    let mut controller = Controller::new();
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

        let report = read_report(&state, game.as_ref());
        let report = match report {
            Ok(report) => report,
            Err(error) => {
                state
                    .write()
                    .expect("state lock")
                    .log(format!("could not read the squad: {error}"));
                game = None;
                thread::sleep(POLL_INTERVAL);
                continue;
            }
        };

        match controller.check(&report.status) {
            Action::Wait => state
                .write()
                .expect("state lock")
                .log("waiting for a loaded save"),
            Action::StillWaiting => {}
            Action::Start => state.write().expect("state lock").log(format!(
                "watching from {}; loaded {} players",
                date(&report.status),
                report.player_count
            )),
            Action::Reload => state.write().expect("state lock").log(format!(
                "save loaded; reloaded {} players, baseline reset to {}",
                report.player_count,
                date(&report.status)
            )),
            Action::Nothing => {}
            Action::Reset(error) => state
                .write()
                .expect("state lock")
                .log(format!("month check failed: {error}; baseline reset")),
            Action::Grow => grow(&state, &mut game, &report),
        }

        state.write().expect("state lock").publish(&report);
        thread::sleep(POLL_INTERVAL);
    }
}

/// 读取一轮状态和球员；未读档时返回空报告。
fn read_report(state: &Arc<RwLock<State>>, game: Option<&Game>) -> Result<Report, String> {
    let Some(game) = game else {
        return Ok(Report::empty(Status {
            date: None,
            loads: None,
        }));
    };
    let status = game.status();
    if !is_loaded(&status) {
        return Ok(Report::empty(status));
    }
    let players = game.players()?;
    let config = state.read().expect("state lock").config().clone();
    Ok(Report::from_players(status, &players, &config))
}

/// 月份前进时写入 CA。
///
/// 空计划只记录一行日志。写入前建立读写会话，写完整批后恢复只读会话；恢复失败时保留
/// 读写会话继续读取，只写标准错误。任一条写入失败视为致命错误，记录日志后退出。
fn grow(state: &Arc<RwLock<State>>, game: &mut Option<Game>, report: &Report) {
    let status = date(&report.status);
    if report.changes.is_empty() {
        state
            .write()
            .expect("state lock")
            .log(format!("{status}: no CA changes"));
        return;
    }

    match write_changes(game, &report.changes) {
        Ok(written) => state
            .write()
            .expect("state lock")
            .log(format!("{status}: wrote CA for {written} players")),
        Err(error) => {
            state
                .write()
                .expect("state lock")
                .log(format!("watch error: {error}"));
            std::process::exit(1);
        }
    }
}

/// 用读写会话写一批 CA，然后恢复只读会话。
fn write_changes(game: &mut Option<Game>, changes: &[CaChange]) -> Result<usize, String> {
    let writable = Game::connect_writable()?;
    let result = writable.write_ca(changes);
    match Game::connect() {
        Ok(read_only) => *game = Some(read_only),
        Err(error) => {
            eprintln!("could not restore the read-only session: {error}");
            *game = Some(writable);
        }
    }
    if !result.failed.is_empty() {
        let reasons = result
            .failed
            .iter()
            .take(3)
            .map(|(uid, reason)| format!("{uid}: {reason}"))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(format!("{} writes failed: {reasons}", result.failed.len()));
    }
    Ok(result.written.len())
}

/// 返回日志里的日期；已读档时总会有日期。
fn date(status: &Status) -> String {
    status
        .date
        .map(|date| crate::model::date_text(&date))
        .unwrap_or_else(|| "unknown".to_owned())
}
