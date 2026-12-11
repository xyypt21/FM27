//! 供 Python 等外部程序驱动的 JSON 桥：连接游戏、解析请求、执行命令并写回响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{...},"new_ca":102}]}
//! ```
//!
//! 每个响应固定是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。
//! 请求不是合法 JSON、`cmd` 未知或字段缺失时返回错误，桥继续等待下一行；空行忽略。
//!
//! 启动时建立只读会话；`write_ca` 在写入前换成读写会话，写完再切回只读。恢复失败
//! 只写标准错误，不改变写入响应。关闭标准输入时退出。会话只存在于本进程内，游戏退出
//! 或读档切换后读取会返回错误，调用方重新启动桥进程即可。只做定向读取和 CA 写入，
//! 不扫描总表。

use std::io::{self, BufRead, BufWriter, Write};

use fmlibre_core::{ArraySource, Session, find_game};
use fmlibre_mem::Process;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::human::human_team_players;
use crate::players::{Player, write_player_ability};

/// 一次读取到的游戏状态，供桥返回给命令行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameStatus {
    /// `YYYY-MM-DD`；读不到日期时为 `None`。
    pub(crate) game_date: Option<String>,
    /// 游戏启动以来读过的存档数；读不到时为 `None`。
    pub(crate) loads: Option<u64>,
}

/// 读取当前日期和存档计数。
pub(crate) fn game_status(session: &Session) -> GameStatus {
    GameStatus {
        game_date: session
            .game_date()
            .map(|date| format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)),
        loads: session.loads(),
    }
}

/// 找到正在运行的 FM27，以只读方式打开并建立读取会话。
pub(crate) fn connect() -> Result<Session, String> {
    connect_with(false)
}

/// 找到正在运行的 FM27，以读写方式打开并建立会话。
pub(crate) fn connect_writable() -> Result<Session, String> {
    connect_with(true)
}

/// 打开游戏进程并读取 build layout；`writable` 决定是否申请写权限。
///
/// 两条连接路径共用这里，失败时保留进程号和上游错误，方便命令行判断是游戏没启动
/// 还是 layout 读取失败。
fn connect_with(writable: bool) -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    let process = if writable {
        Process::open_read_write(pid)
    } else {
        Process::open_read(pid)
    }
    .map_err(|error| format!("could not open process {pid}: {error}"))?;
    Session::connect(process, ArraySource::ProfileFirst)
        .map_err(|error| format!("could not read the game: {error}"))
}

/// 一行请求里的命令，用 JSON 的 `cmd` 字段区分。
#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub(crate) enum Command {
    /// 读取游戏日期和存档计数。
    Status,
    /// 读取人类经理控制的所有球员。
    Players,
    /// 逐条写回调用方算好的 CA。
    WriteCa { changes: Vec<CaChange> },
}

/// 一次 CA 写入：完整的球员读取结果和要写的新 CA。
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub(crate) struct CaChange {
    /// 完整的球员读取结果；写入时使用其中的地址、偏移和 UID。
    pub(crate) player: Player,
    /// 调用方算好的目标 CA，必须在 `1..=200` 且不高于 PA。
    pub(crate) new_ca: u16,
}

/// 会话状态；日期和存档数读不到时都是 null。
pub(crate) fn status(session: &Session) -> Value {
    let status = game_status(session);
    json!({
        "game_date": status.game_date,
        "loads": status.loads,
    })
}

/// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
pub(crate) fn players(session: &Session) -> Result<Value, String> {
    let players = human_team_players(session)?;
    Ok(json!({ "players": players }))
}

/// 逐条写入 CA，单条失败写在独立的 `failed` 里，不影响其他条目。
pub(crate) fn write_ca(session: &Session, changes: Vec<CaChange>) -> Result<Value, String> {
    let mut written = Vec::new();
    let mut failed = Vec::new();
    for CaChange { player, new_ca } in changes {
        match write_player_ability(session, &player, new_ca) {
            Ok(()) => written.push(json!({ "uid": player.uid, "new_ca": new_ca })),
            Err(error) => failed.push(json!({ "uid": player.uid, "reason": error })),
        }
    }
    Ok(json!({ "written": written, "failed": failed }))
}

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
///
/// 解析失败直接返回错误响应。`write_ca` 先换成读写会话，写完再切回只读；恢复失败
/// 只写标准错误，不改变这次写入的结果，避免把已经写成功的内存报成失败。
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
