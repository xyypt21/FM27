# 定向读取：入口与接口（`lib.rs`）

文件：`crates/fm27-game-read/src/lib.rs`

## 这个文件写什么

`lib.rs` 是 `fm27-game-read` 的入口，只做四件事：

1. 声明并连接内部的读取模块；
2. 定义 `GameRead` 扩展 trait，并把它实现给上游的 `Session`；
3. 重新导出窗口需要的三个结果类型；
4. 提供连接游戏和格式化日期的公共函数。

它本身不解析任何内存偏移。俱乐部、球队、球员和转会的读取分别在同目录的
`clubs.rs`、`squad.rs`、`players.rs`、`transfer.rs` 里；中文名来自 `names.rs`
读取的游戏安装目录语言库。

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

模块声明是私有的，调用方看不到内部文件；只通过 `GameRead` 和三个
`pub use` 类型使用这个 crate。

## `GameRead` trait

```rust
pub trait GameRead {
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, MoveError>;
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, MoveError>;
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, MoveError>;
}
```

### 为什么用 trait

`Session` 是上游 `fmlibre-core` 的类型，本仓库不能给它增加固有方法。把这些读取
定义成本地 trait，再为 `Session` 实现，就能保留调用方熟悉的写法：

```rust
use fm27_game_read::GameRead;

session.human_clubs()?;
session.team_players(team)?;
```

这样做还有两个好处：

- 窗口不需要知道读取代码在哪个内部模块，只需要 `use fm27_game_read::GameRead`；
- 上游类型和本仓库的 FM27 专用逻辑保持分开，升级上游时不会被本地方法缠住。

trait 的实现只是逐项转发，没有额外逻辑：

```rust
impl GameRead for Session {
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String> {
        clubs::human_clubs(self)
    }

    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, MoveError> {
        squad::team_players(self, team)
    }

    // ...
}
```

### 三个结果类型

`ClubIdentity`、`TeamPlayer`、`AgreedMove` 定义在内部模块里，由 `lib.rs` 统一导出。
它们不是上游类型，因为上游没有“定向读取结果”这一层抽象；但它们的所有字段仍然
来自上游的 layout。

窗口只依赖 `fm27_game_read`，不需要同时记住“类型来自 fm27-game-read，方法来自
fmlibre-core”。

## 连接游戏

```rust
pub fn connect() -> Result<Session, String> {
    let pid = find_game(None)?;
    let process = Process::open_read_write(pid)?;
    Session::connect(process, ArraySource::ProfileFirst)
}
```

`connect` 做三件事：

1. 用上游的 `find_game` 找到正在运行的 FM27；
2. 以可读写方式打开进程；
3. 交给 `Session::connect`，由上游读取构建 layout 与 profile。

这里不自己解析 PE/Mach-O，也不保存偏移表。偏移和 layout 的维护属于上游。

以可读写方式打开，是因为增长窗口不只是读取：它在预览之后还要写入 CA。读取层
本身仍然只读，写操作由上层决定。

`ArraySource::ProfileFirst` 表示建立会话时优先按构建 profile 定位数组。具体
数组位置由上游处理，本 crate 不参与。

## 日期格式化

```rust
pub fn date_text(date: FmDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
}
```

窗口和日志都需要 `YYYY-MM-DD`。把格式化放在这里，避免每个 GUI 各写一遍，也避免
界面代码直接拼 `FmDate` 的字段。

## 平台限制

```rust
#![cfg(any(windows, target_os = "macos"))]
```

`fmlibre-mem` 的进程读取只在 Windows 和 macOS 上实现。其他平台不编译这个 crate，
而不是留下无法工作的空实现。

## 为什么入口文件这么薄

入口只负责“把东西接起来”：

- 具体读取规则放在各自的文件里，便于按主题检查和修改；
- `lib.rs` 不出现 layout 偏移，升级上游时这里通常不需要改；
- 窗口依赖的是稳定的 `GameRead` 接口，而不是内部模块的函数签名。

## 相关文件

- [clubs.md](clubs.md)：`club_at`、`human_clubs`
- [squad.md](squad.md)：球队、名单、关联球队
- [players.md](players.md)：`TeamPlayer` 和单个球员的读取
- [names.md](names.md)：从游戏语言库查中文名
- [transfer.md](transfer.md)：`AgreedMove` 和已同意的转会
- [pointer_list.md](pointer_list.md)：列表读取
