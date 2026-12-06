# 定向读取的入口与接口（`lib.rs`）

文件：`rust/crates/fm27-game-read/src/lib.rs`

## 为什么需要这个文件

这个 crate 是 Rust 和 Python 之间唯一的读取层，而 `lib.rs` 是它的公共边界。没有它，
上游 `fmlibre-core` 的 `Session` 只会暴露通用的编辑器读取能力，桥和 Python 就得各自
知道“人类经理的俱乐部怎么找、球队名单怎么读、过期转会怎么筛”这些 FM27 专用规则。

它存在的意义不是再包一层，而是把三件事固定下来：

1. **一个稳定的调用面**：`GameRead` trait。桥只依赖这五个方法，不依赖内部模块。
2. **一组明确的结果类型**：`ClubIdentity`、`TeamPlayer`、`AgreedMove`。
3. **一个可复用的连接方式**：`connect()` 负责找进程、开读写、建会话。

它自己不做任何偏移解析。俱乐部、球队、球员、转会和中文字库分别在
`clubs.rs`、`squad.rs`、`players.rs`、`transfer.rs`、`names.rs` 里，模块声明是私有的。

```rust
mod clubs;
mod names;
mod players;
mod pointer_list;
mod squad;
mod transfer;

pub use clubs::ClubIdentity;
pub use players::TeamPlayer;
pub use transfer::AgreedMove;
```

## `GameRead`：为什么必须是 trait

`Session` 是上游类型，本仓库不能给它加固有方法。把读取定义成本地 trait 再为
`Session` 实现，是唯一既能保留 `session.team_players(team)` 这种写法、又不碰上游
源码的办法：

```rust
pub trait GameRead {
    fn human_club(&self) -> Result<ClubIdentity, String>;
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, MoveError>;
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, MoveError>;
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, MoveError>;
}
```

这样划分还有两个直接好处：

- 桥和 Python 只面对这五个语义方法，不需要知道内部模块怎么分层；
- 上游 `Session` 的 API 变化只会影响 `impl GameRead for Session` 这一小段转发，
  不会沿着调用方扩散。

实现只做逐项转发，不在这里追加业务规则：

```rust
impl GameRead for Session {
    fn human_club(&self) -> Result<ClubIdentity, String> {
        clubs::human_club(self)
    }
    // ...
}
```

## 为什么结果类型定义在内部模块

`ClubIdentity`、`TeamPlayer`、`AgreedMove` 都不是上游类型，而是“定向读取之后、给
调用方使用”的形状。上游没有这一层，因为上游是通用编辑器，不假定你要读哪几类对象。

把它们定义在各自的读取文件里、由 `lib.rs` 统一导出，可以让数据结构和产生它的代码
放在一起，同时让外部只记住一个 crate 名。字段仍然全部来自上游 layout，本 crate 不
维护任何偏移表。

## `connect`：为什么读也要可写

```rust
pub fn connect() -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    let process = Process::open_read_write(pid).map_err(|error| error.to_string())?;
    Session::connect(process, ArraySource::ProfileFirst).map_err(|error| error.to_string())
}
```

读取层本身不写内存，但增长工具要在预览之后写 CA。写操作需要可读写的进程句柄，而
打开进程是一次性的代价，所以连接阶段直接以读写方式打开。真正写不写、写什么，由
桥和 Python 的规则决定，这个 crate 不替它们做决定。

`ArraySource::ProfileFirst` 让上游优先按构建 profile 定位数组。PE/Mach-O 解析、
profile 匹配和偏移维护都属于上游，这里只调用公开入口。

## `date_text`：为什么要有一个格式化函数

```rust
pub fn date_text(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}
```

游戏日期以“年 + 一年中的第几天”的形式存在，而桥的 JSON、Python 的日志和界面都
需要 `YYYY-MM-DD`。把转换放在读取层，避免每个调用方各写一遍，也避免调用方直接拼
`FmDate` 的字段。格式变化时只改这一处。

## 平台限制

```rust
#![cfg(windows)]
```

`fmlibre-mem` 的进程读取在这个项目里只用于 Windows。整个 crate 在其他平台不编译，
而不是留下能通过编译却运行不了的空实现。这样 CI 和调用方都不会误以为支持跨平台。

## 为什么入口保持薄

`lib.rs` 只负责“把东西接起来”：

- 读取规则按主题放在各自的文件里，检查时可以单独看一个文件；
- 这里不出现 layout 偏移，升级上游时通常不需要改；
- 调用方依赖的是 `GameRead`，内部模块可以调整而不破坏接口。

## 相关文件

- [clubs.md](clubs.md)：人类经理执教的俱乐部
- [squad.md](squad.md)：球队、名单、关联球队
- [players.md](players.md)：单个球员与 `TeamPlayer`
- [names.md](names.md)：从游戏语言库查中文名
- [transfer.md](transfer.md)：已同意的转会
- [pointer_list.md](pointer_list.md)：通用指针列表读取
