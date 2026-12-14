//! 连接 FM27 进程并读写游戏状态。
//!
//! [`Game`] 是游戏读写的唯一入口：连接、读取状态、展开球员名单和写回 CA 都在这里。
//! 桥和后续的纯 Rust 进程都只调用它，不再各自查找进程或解释 layout。
//!
//! 会话只在当前进程内有效。游戏退出或读档切换后，读取会返回错误，调用方重新
//! [`Game::connect`] 即可；写 CA 时用 [`Game::connect_writable`] 打开读写会话，写完
//! 再重新连接一个只读会话。

use crate::{CaChange, Player, Status};
use fmlibre_core::{ArraySource, Session, find_game};
use fmlibre_mem::Process;

use crate::human::read_players;
use crate::players::write_player_ca;

/// 一批 CA 写入的结果。
///
/// 单条失败不影响其他条目：成功的 UID 和新的 CA 在 `written`，失败的 UID 和原因在
/// `failed`，两边的顺序都和输入一致。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WriteResult {
    /// 写入成功的 `(UID, 新 CA)`。
    pub written: Vec<(u32, u16)>,
    /// 写入失败的 `(UID, 原因)`。
    pub failed: Vec<(u32, String)>,
}

/// 一个已经连接到游戏的会话。
///
/// 构造时读取 build layout；之后的状态查询和球员读取都复用同一个会话。`Game` 不
/// 实现 `Send`，因为底层的进程句柄和 layout 只在创建它的线程里使用。
pub struct Game {
    session: Session,
}

impl Game {
    /// 找到正在运行的 FM27，以只读方式打开并建立会话。
    ///
    /// # Errors
    ///
    /// 找不到游戏进程、进程打不开，或读不到 build layout 时返回错误。
    pub fn connect() -> Result<Self, String> {
        Self::connect_with(false)
    }

    /// 找到正在运行的 FM27，以读写方式打开并建立会话。
    ///
    /// # Errors
    ///
    /// 找不到游戏进程、进程打不开或没有写权限，或读不到 build layout 时返回错误。
    pub fn connect_writable() -> Result<Self, String> {
        Self::connect_with(true)
    }

    /// 打开游戏进程并读取 build layout；`writable` 决定是否申请写权限。
    fn connect_with(writable: bool) -> Result<Self, String> {
        let pid = find_game(None).map_err(|error| error.to_string())?;
        let process = if writable {
            Process::open_read_write(pid)
        } else {
            Process::open_read(pid)
        }
        .map_err(|error| format!("could not open process {pid}: {error}"))?;
        let session = Session::connect(process, ArraySource::ProfileFirst)
            .map_err(|error| format!("could not read the game: {error}"))?;
        Ok(Self { session })
    }

    /// 读取当前游戏日期和存档计数；读不到的字段是 `None`。
    ///
    /// 日期来自上游的 `FmDate`，没有日期时用 [`Status::unloaded`]。存档计数是上游的
    /// `u64`，超出 `i64` 的情况不可能出现，转换失败时按未读到处理。
    pub fn status(&self) -> Status {
        let loads = self
            .session
            .loads()
            .and_then(|value| i64::try_from(value).ok());
        match self.session.game_date() {
            Some(date) => Status::loaded(date.year, date.month, date.day, loads)
                .unwrap_or_else(|| Status::unloaded(loads)),
            None => Status::unloaded(loads),
        }
    }

    /// 人类经理控制的所有球队的球员，每名球员按 UID 只出现一次。
    ///
    /// 返回的球员还没有增长规则需要的上限、EPA 和 ECA，由调用方用
    /// [`crate::rate`] 补齐。
    ///
    /// # Errors
    ///
    /// 读取俱乐部、球队或球员失败，或检测到重复时返回错误。
    pub fn players(&self) -> Result<Vec<Player>, String> {
        read_players(&self.session)
    }

    /// 逐条写入 CA，单条失败只进入 [`WriteResult::failed`]。
    ///
    /// 调用前必须用 [`Game::connect_writable`] 建立可写会话。每条都先复查 UID 和旧
    /// CA，再写入并回读确认。
    pub fn write_ca(&self, changes: &[CaChange]) -> WriteResult {
        let mut result = WriteResult::default();
        for change in changes {
            let player = change.player();
            match write_player_ca(&self.session, player, change.new_ca()) {
                Ok(()) => result.written.push((player.uid(), change.new_ca())),
                Err(error) => result.failed.push((player.uid(), error)),
            }
        }
        result
    }
}
