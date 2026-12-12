//! 桥的主循环和请求分发。
//!
//! 启动时先占住单实例锁，再用 [`crate::game_session::connect`] 建立只读会话，然后逐行读
//! 标准输入，交给 [`run`] 处理；空行忽略，关闭标准输入时退出。响应写到标准输出并
//! 立即刷新。
//!
//! 已经有一个桥在运行时，新进程不连接游戏，而是用一条协议错误响应第一条请求并退出，
//! 让调用方拿到明确原因。
//!
//! `write_ca` 需要写权限：分发时临时建立读写会话，整批写完后重新建立只读会话。
//! 恢复失败只写标准错误，不改变已经返回的写入结果。会话只存在于本进程内，游戏退出
//! 或读档后需要重启桥进程。请求形状见 [`crate::protocol`]，命令实现见
//! [`crate::commands`]。

use std::io::{self, BufRead, BufWriter, Write};

use fmlibre_core::Session;
use serde_json::Value;

use crate::commands;
use crate::instance;
use crate::protocol::{Command, failure, success};
use crate::game_session::{connect, connect_writable};

/// 运行桥的主循环，直到标准输入关闭。
pub(crate) fn run_bridge() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    let _lock = match instance::acquire() {
        Ok(lock) => lock,
        Err(error) => {
            let _ = writeln!(out, "{}", failure(error));
            let _ = out.flush();
            return;
        }
    };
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
///
/// 解析失败直接返回错误响应。`write_ca` 先换成读写会话，写完再切回只读；恢复失败
/// 只写标准错误，不改变这次写入的结果，避免把已经写成功的内存报成失败。
pub(crate) fn run(session: &mut Session, request: &str) -> Value {
    let command = match serde_json::from_str::<Command>(request) {
        Ok(command) => command,
        Err(error) => return failure(error.to_string()),
    };
    match command {
        Command::Status => success(commands::status(session)),
        Command::Players => match commands::players(session) {
            Ok(data) => success(data),
            Err(error) => failure(error),
        },
        Command::WriteCa { changes } => {
            let writable = match connect_writable() {
                Ok(session) => session,
                Err(error) => return failure(error),
            };
            *session = writable;
            let response = success(commands::write_ca(session, changes));
            match connect() {
                Ok(read_only) => *session = read_only,
                Err(error) => eprintln!("could not restore the read-only session: {error}"),
            }
            response
        }
    }
}
