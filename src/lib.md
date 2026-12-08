# `lib.rs`

根 crate `fm27-read` 的入口。它把游戏连接和对外类型收在一起，`tools/` 下的二进制只依赖这个库。

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [human.md](human.md) | 训练经理 → 人类经理执教的俱乐部 |
| [players.md](players.md) | 单个球员对象 → 姓名、生日、CA、PA |
| [squad.md](squad.md) | 俱乐部 → 所有球队 → 球员名单 |
| [upstream.md](upstream.md) | 上游私有代码的逐字副本、来源与维护检查 |

## 模块

```rust
mod human;
mod players;
mod squad;
mod upstream;
```

| 模块 | 内容 |
| --- | --- |
| `human` | 训练经理 → 人类俱乐部 |
| `players` | 球员对象 → 姓名、生日、CA、PA |
| `squad` | 俱乐部 → 所有球队 → 球员名单 |
| `upstream` | 上游私有代码的逐字副本，只改公开性 |

调用关系是单向的：

```text
connect
   │
   ▼
human_clubs ──► Club
   │
   ▼
human_team_players
   ├─ club_teams   ──► PointerList  (upstream)
   └─ team_players ──► read_player  ──► class_of + PlayerLayout::at
```

`players` 和 `squad` 使用 `human` 读到的俱乐部，但 `human` 不反向依赖它们；`upstream` 只提供上游代码，不包含本仓库的业务组合。

对外只导出读取结果，不导出内部结构：

```rust
pub use human::{Club, human_clubs};
pub use squad::{SquadPlayer, human_team_players};
```

这样工具看到的是“俱乐部”和“球员”，不是偏移、指针列表或游戏对象地址。以后内部换实现，工具的代码不用跟着改。

## `#![cfg(windows)]`

整个 crate 只在 Windows 上编译。上游的进程读取依赖 Windows 实现；在其他平台上这个库没有可做的事，所以直接不编译。

## `connect`

```rust
pub fn connect() -> Result<Session, String> {
    let pid = find_game(None).map_err(|error| error.to_string())?;
    let process = Process::open_read(pid)?;
    Session::connect(process, ArraySource::ProfileFirst)
}
```

`find_game(None)` 让上游自己找正在运行的 FM27 进程。找到后以只读方式打开进程，再交给 `Session::connect`。

`Session::connect` 由上游完成的主要工作：

- 读游戏 build 指纹，找到当前版本的 layout；
- 按 layout 和 profile 定位实体数组；
- 准备后续读取需要的所有位置。

没有自己实现这些，是因为它们依赖上游维护的 build profile，重复实现只会跟着版本漂移。

两个选择：

- `Process::open_read`：这些工具只读，不需要写权限。用只读句柄能少要一部分权限，也让“不会写内存”成为进程层面的约束。
- `ArraySource::ProfileFirst`：有可用的 build profile 就按它定位，缺的部分再搜索。`ScanOnly` 会跳过 profile、全部靠扫描，对这一版没有必要。

失败时统一转成 `String`。工具只关心“有没有读到”和“为什么没读到”，用不上上游的 `SessionError` 分类。

## 读取函数

```rust
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String>
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String>
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String>
```

`human`、`players`、`squad` 都通过这三个函数读内存。上游的 `Process::read_u16` / `read_u32` / `read_u64` 返回 `fmlibre_mem::Error`，每个调用点都写 `map_err` 会很重复，错误格式也容易不一致。这里集中转换，失败时统一为：

```text
could not read 0x<地址>: <上游错误>
```

`read_u16` 多做一步：上游没有 `read_u16`，只提供 `read_bytes`，所以这里读 2 字节后按小端拼成 `u16`。

宽度不能互换：用 `read_u64` 读 UID 会把后面的字段也读进来，用 `read_u32` 读指针会截断。`upstream.rs` 是上游逐字副本，仍直接调用 `Process` 的方法，不使用这三个函数。

## 必要性

- 没有这个文件，每个工具都要自己找进程、自己 `Session::connect`、自己处理错误文本，各工具的代码会逐渐不一致。
- 连接是唯一需要 `ArraySource` 和 `Process` 的地方。把它收在库里，工具就不必直接依赖 `fmlibre-core` / `fmlibre-mem`。
- 固定宽度的读取也放在这里，`human`、`players`、`squad` 共用同一套错误文本，不再各写一遍 `map_err`。
- 这里不做扫描、不做写回、不解析命令行。库只负责“连上并读”。

上游如果以后提供更直接的连接函数，这个文件可以变薄；当前的作用是固定一个入口，而不是锁死实现。
