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
//! 启动时自动建立只读会话；`write_ca` 在写入前换成读写会话，写完再切回只读。关闭标准输入时退出。
//! 连接建立后会话只存在于本进程内；游戏退出或读档切换后读取会返回错误，调用方重新启动
//! 桥进程即可。只做定向读取和 CA 写入，不扫描总表。

use std::io::{self, BufRead, BufWriter, Write};

use fmlibre_core::Session;
use serde_json::{Value, json};

use crate::protocol::{Command, players, status, write_ca};
use crate::session::{connect, connect_writable};

/// 运行桥的主循环，直到标准输入关闭。
pub(crate) fn run_bridge() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let mut session = match connect() {
        Ok(session) => session,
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
pub(crate) fn run(session: &mut Session, request: &str) -> Value {
    let command = match parse(request) {
        Ok(command) => command,
        Err(response) => return response,
    };
    match command {
        Command::Status => success(status(session)),
        Command::Players => match players(session) {
            Ok(data) => success(data),
            Err(error) => failure(error),
        },
        Command::WriteCa { changes } => {
            let writable = match connect_writable() {
                Ok(session) => session,
                Err(error) => return failure(error),
            };
            *session = writable;
            let response = match write_ca(session, changes) {
                Ok(data) => success(data),
                Err(error) => failure(error),
            };
            match connect() {
                Ok(read_only) => *session = read_only,
                Err(error) => eprintln!("could not restore the read-only session: {error}"),
            }
            response
        }
    }
}

/// 把一行请求解析成命令；格式不对时返回要写回的错误响应。
pub(crate) fn parse(request: &str) -> Result<Command, Value> {
    serde_json::from_str(request).map_err(|error| failure(format!("invalid request: {error}")))
}

pub(crate) fn success(data: Value) -> Value {
    json!({ "ok": true, "data": data })
}

pub(crate) fn failure(message: impl Into<String>) -> Value {
    json!({ "ok": false, "error": message.into() })
}
