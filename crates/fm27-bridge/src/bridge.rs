//! 供 Python 等外部程序驱动的 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"connect"}
//! {"cmd":"connect","writable":false}
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{"uid":1,"name":"A B","address":4096,"kind":0,"age":245,"current_ability":100,"potential_ability":120},"new_ca":102}]}
//! {"cmd":"quit"}
//! ```
//!
//! 每个响应是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。
//! 发送 `quit` 或关闭标准输入都会退出。
//!
//! 连接建立后会话只存在于本进程内；游戏退出或读档切换后读取会返回错误，
//! 调用方重新发送 `connect` 即可。只做定向读取和 CA 写入，不扫描总表。

use std::io::{self, BufRead, BufWriter, Write};

use serde_json::{Value, json};

use fm27_read::{Session, connect, connect_writable, game_running};

use crate::command::Command;
use crate::handlers::{players, status, write_ca};

/// 运行桥的主循环，直到收到 `quit` 或标准输入关闭。
pub(crate) fn run_bridge() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut session: Option<Session> = None;

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let (response, quit) = run(&mut session, &line);
        if writeln!(out, "{response}")
            .and_then(|()| out.flush())
            .is_err()
        {
            break;
        }
        if quit {
            break;
        }
    }
}

/// 处理一行请求，返回要写回的响应和是否在写回后退出。
pub(crate) fn run(session: &mut Option<Session>, request: &str) -> (Value, bool) {
    let command = match serde_json::from_str(request) {
        Ok(command) => command,
        Err(error) => return (failure(format!("invalid request: {error}")), false),
    };
    match command {
        Command::Connect { writable } => {
            let connected = if writable {
                connect_writable()
            } else {
                connect()
            };
            match connected {
                Ok(connected) => {
                    let data = status(Some(&connected));
                    *session = Some(connected);
                    (success(data), false)
                }
                Err(error) => (failure(error), false),
            }
        }
        Command::Status => {
            drop_dead_session(session);
            (success(status(session.as_ref())), false)
        }
        Command::Players => {
            drop_dead_session(session);
            match session.as_ref() {
                None => (not_connected(), false),
                Some(session) => match players(session) {
                    Ok(data) => (success(data), false),
                    Err(error) => (failure(error), false),
                },
            }
        }
        Command::WriteCa { changes } => {
            drop_dead_session(session);
            match session.as_ref() {
                None => (not_connected(), false),
                Some(session) => match write_ca(session, changes) {
                    Ok(data) => (success(data), false),
                    Err(error) => (failure(error), false),
                },
            }
        }
        Command::Quit => (success(Value::Null), true),
    }
}

/// 游戏进程退出后丢弃旧会话，让下一次 `connect` 重新打开。
fn drop_dead_session(session: &mut Option<Session>) {
    if session
        .as_ref()
        .is_some_and(|session| !game_running(session))
    {
        *session = None;
    }
}

fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}

fn not_connected() -> Value {
    failure(r#"not connected; send {"cmd":"connect"} first"#)
}
