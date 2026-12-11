//! 连接 FM27 进程并读取游戏状态。
//!
//! 桥启动时用 [`connect`] 建立只读会话；需要写 CA 时用 [`connect_writable`] 临时
//! 打开读写会话，写完再由调用方切回只读。两条路径共用同一套进程查找和 layout 读取，
//! 失败时保留进程号和上游错误，方便判断是游戏没启动还是 layout 读取失败。
//!
//! 会话只在当前进程内有效。游戏退出或读档切换后，读取会返回错误，调用方重新启动桥
//! 进程即可。

use fmlibre_core::{ArraySource, Session, find_game};
use fmlibre_mem::Process;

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
///
/// # Errors
///
/// 找不到游戏进程、进程打不开，或读不到 build layout 时返回错误。
pub(crate) fn connect() -> Result<Session, String> {
    connect_with(false)
}

/// 找到正在运行的 FM27，以读写方式打开并建立会话。
///
/// # Errors
///
/// 找不到游戏进程、进程打不开或没有写权限，或读不到 build layout 时返回错误。
pub(crate) fn connect_writable() -> Result<Session, String> {
    connect_with(true)
}

/// 打开游戏进程并读取 build layout；`writable` 决定是否申请写权限。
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
