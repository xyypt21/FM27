//! 供 Python 等外部程序驱动的 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{"uid":1,"name":"A B","address":4096,"kind":0,"age":245,"current_ability":100,"potential_ability":120},"new_ca":102}]}
//! ```
//!
//! 每个响应是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。
//! 启动时自动建立只读会话；`write_ca` 需要写入时会替换成读写会话。关闭标准输入时退出。
//!
//! 连接建立后会话只存在于本进程内；游戏退出或读档切换后读取会返回错误，
//! 调用方重新发送 `connect` 即可。只做定向读取和 CA 写入，不扫描总表。

use std::io::{self, BufRead, BufWriter, Write};

use serde_json::{Value, json};

use fm27_read::{Session, connect, connect_writable};

use crate::command::Command;
use crate::handlers::{players, status, write_ca};

/// 运行桥的主循环，直到标准输入关闭。
pub(crate) fn run_bridge() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut session = match connect() {
        Ok(session) => Some(session),
        Err(error) => {
            eprintln!("{error}");
            return;
        }
    };

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let response = run(&mut session, &line);
        if writeln!(out, "{response}")
            .and_then(|()| out.flush())
            .is_err()
        {
            break;
        }
    }
}

/// 处理一行请求，返回要写回的响应。
pub(crate) fn run(session: &mut Option<Session>, request: &str) -> Value {
    let command = match serde_json::from_str(request) {
        Ok(command) => command,
        Err(error) => return failure(format!("invalid request: {error}")),
    };
    match command {
        Command::Status => success(status(session.as_ref())),
        Command::Players => match session.as_ref() {
            None => not_connected(),
            Some(session) => match players(session) {
                Ok(data) => success(data),
                Err(error) => failure(error),
            },
        },
        Command::WriteCa { changes } => {
            let session = match writable_session(session) {
                Ok(session) => session,
                Err(error) => return failure(error),
            };
            match write_ca(session, changes) {
                Ok(data) => success(data),
                Err(error) => failure(error),
            }
        }
    }
}

/// 写入前确保会话可写；只读会话会被替换成新的读写会话。
fn writable_session(session: &mut Option<Session>) -> Result<&Session, String> {
    let writable = session
        .as_ref()
        .is_some_and(|session| session.process.can_write());
    if !writable {
        *session = Some(connect_writable()?);
    }
    Ok(session.as_ref().expect("the session was just connected"))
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
