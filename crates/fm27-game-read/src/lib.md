# `lib.rs` — 读取层入口

## 职责

`fm27-game-read` 的唯一入口文件，负责：

- 连接正在运行的 FM27；
- 定义 `GameRead` 接口；
- 把接口实现委托给各读取模块；
- 对外重新导出数据类型。

窗口和测试只依赖这里，不需要知道内部模块怎么划分。

## 公开接口

```rust
pub fn connect() -> Result<Session, String>;
pub fn date_text(date: FmDate) -> String;

pub trait GameRead {
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String>;
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String>;
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String>;
}

pub use club::ClubIdentity;
pub use player::TeamPlayer;
pub use transfer::AgreedMove;
```

## 连接

```rust
connect()
  → find_game()
  → Process::open_read_write()
  → Session::connect(process, ArraySource::ProfileFirst)
```

`Session` 会读取构建的 layout 与 profile，之后所有读取都通过它完成。

## 委托关系

`impl GameRead for Session` 每个方法只有一行：

```rust
fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String> {
    squad::team_players(self, team)
}
```

之所以不把实现分散到各模块的 `impl` 里，是因为 Rust 不允许同一 trait、同一类型存在两个实现块。

## 平台限制

文件开头有：

```rust
#![cfg(any(windows, target_os = "macos"))]
```

整个 crate 只在 Windows 和 macOS 上编译。

## 相关文件

- `club.md`：俱乐部与球队
- `squad.md`：球队名单
- `transfer.md`：已同意转会
- `player.md`：单个球员
- `pointer.md`：指针列表
