# `lib.rs`

根 crate `fm27-read` 的入口。它把游戏连接、对外类型和 JSON 桥收在一起；`tools/` 和 `src/bin/` 下的二进制只依赖这个库。

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [boost.md](boost.md) | 按年龄增加球员 CA、CA/PA 上限与写回 |
| [bridge.md](bridge.md) | 供 Python 等外部程序使用的 JSON 桥 |
| [human.md](human.md) | 训练经理 → 人类经理控制的所有俱乐部 |
| [players.md](players.md) | 单个球员对象 → 姓名、年龄、CA、PA |
| [squad.md](squad.md) | 受控球队 → 球员名单 |
| [teams.md](teams.md) | 俱乐部 → 球队列表 |
| [upstream.md](upstream.md) | 上游私有代码的逐字副本、来源与维护检查 |

## 模块

```rust
mod boost;
mod bridge;
mod human;
mod players;
mod squad;
mod teams;
mod upstream;
```

| 模块 | 内容 |
| --- | --- |
| `boost` | 按年龄增加 CA，按 PA 比例限制并写回 |
| `bridge` | 逐行 JSON 协议，供 Python 等外部程序调用 |
| `human` | 训练经理 → 人类经理控制的所有俱乐部，含关联俱乐部 |
| `players` | 球员对象 → 姓名、年龄、CA、PA |
| `squad` | 受控球队 → 球员名单 |
| `teams` | 俱乐部 → 它自己的球队 |
| `upstream` | 上游私有代码的逐字副本，只改公开性 |

调用关系是单向的：

```text
connect / connect_writable
   │
   ▼
managed_clubs ──► Club
   ├─ keeper_club ──► 训练经理的第一个 keeper
   └─ linked_clubs ──► 关联球队所属的俱乐部
   │
   ▼
managed_teams ──► team_addresses ──► PointerList
   │
   ▼
   Team
   ▼
human_team_players ──► PointerList + read_player
   ├─ plan_human_team_abilities ──► human_team_players，只算不写
   └─ boost_human_team_abilities ──► plan_human_team_abilities + write_current_ability
```

`human` 从训练经理的 keeper 列表得到受控俱乐部，再用关联球队补上 B 队所属的俱乐部。`teams` 把每个俱乐部展开成球队。`squad` 遍历这些球队读球员。`boost` 只依赖 `squad` 的名单和 `players` 的写回；`upstream` 只提供上游代码，不包含本仓库的业务组合。

对外只导出结果和写回操作，不导出内部结构：

```rust
pub use fmlibre_core::Session;

pub use boost::{AbilityAges, boost_human_team_abilities, plan_human_team_abilities, validate_boost};
pub use boost::PlannedChange;
pub use bridge::run_bridge;
pub use human::{Club, managed_clubs};
pub use players::{Player, write_player_ability};
pub use squad::human_team_players;
pub use teams::{Team, managed_teams};

pub struct GameStatus { ... }
pub fn game_status(session: &Session) -> GameStatus
```

这样工具看到的是“俱乐部”“球队”和“球员”，不是偏移、指针列表或游戏对象地址。以后内部换实现，工具的代码不用跟着改。

`Session` 是上游的会话类型。CLI 不需要直接写它的名字；桥要把会话保存在自己的进程里，所以要能引用这个类型，又不必直接依赖 `fmlibre-core`。

`run_bridge` 是库里唯一的无参数入口，只负责跑标准输入输出循环。具体协议、`Command` 和 JSON 响应在 [bridge.md](bridge.md)。因为桥和读取逻辑在同一个 crate，`src/bridge.rs` 可以直接用 `pub(crate)` 的写回函数，不需要为了桥把内部实现全部公开。代价是库的依赖里多了 `serde` 和 `serde_json`，所有使用 `fm27-read` 的二进制都会编译它们。

## `#![cfg(windows)]`

整个 crate 只在 Windows 上编译。上游的进程读取依赖 Windows 实现；在其他平台上这个库没有可做的事，所以直接不编译。

## `connect` 与 `connect_writable`

```rust
pub fn connect() -> Result<Session, String>
pub fn connect_writable() -> Result<Session, String>
```

两个入口共用 `connect_with(writable)`：

```rust
let process = if writable {
    Process::open_read_write(pid)
} else {
    Process::open_read(pid)
}?;
Session::connect(process, ArraySource::ProfileFirst)
```

`find_game(None)` 让上游自己找正在运行的 FM27 进程。只读工具用 `connect`，写入工具用 `connect_writable`。

`Session::connect` 由上游完成的主要工作：

- 读游戏 build 指纹，找到当前版本的 layout；
- 按 layout 和 profile 定位实体数组；
- 准备后续读取需要的所有位置。

没有自己实现这些，是因为它们依赖上游维护的 build profile，重复实现只会跟着版本漂移。

两个选择：

- `Process::open_read` / `open_read_write`：读取工具只要读权限；写入工具需要写权限，但上游仍然拒绝写模块代码，只允许堆数据。
- `ArraySource::ProfileFirst`：有可用的 build profile 就按它定位，缺的部分再搜索。`ScanOnly` 会跳过 profile、全部靠扫描，对这一版没有必要。

失败时统一转成 `String`。工具只关心“有没有读到”和“为什么没读到”，用不上上游的 `SessionError` 分类。

## `game_status`

```rust
pub struct GameStatus {
    pub game_date: Option<String>,
    pub loads: Option<u64>,
    pub writable: bool,
}

pub fn game_status(session: &Session) -> GameStatus
```

把界面需要的三项状态一次读出：游戏日期格式化成 `YYYY-MM-DD`、游戏自己的存档计数、当前会话有没有写权限。

日期和存档计数读不到时返回 `None`，不报错。桥的 `status` 命令会一直轮询这个函数，读档或游戏未加载存档的瞬间不应该让整个进程退出。是否把 `None` 当成错误由调用方决定：`month-ca` 在监视循环里继续等待，桥把 `None` 原样交给 Python。

`writable` 来自 `session.process.can_write()`。桥让调用方在 `connect` 时选择只读或读写；这里只报告实际拿到的权限。

## 带校验的写入

`players::write_player_ability` 由 `lib` 重新导出，供桥使用：

```rust
pub fn write_player_ability(
    session: &Session,
    object: u64,
    expected_uid: u32,
    expected_ca: u16,
    new_ca: u16,
) -> Result<(), String>
```

CLI 的计划和写入在同一次进程里完成，地址不会过期；桥的计划由 Python 保存，写入可能隔一段时间，所以多一层校验。详细步骤见 [players.md](players.md#write_player_ability)。

## 读取函数

```rust
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String>
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String>
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String>
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String>
```

`human`、`teams`、`players`、`squad` 都通过这三个读取函数读内存。上游的 `Process::read_u16` / `read_u32` / `read_u64` 返回 `fmlibre_mem::Error`，每个调用点都写 `map_err` 会很重复，错误格式也容易不一致。这里集中转换，失败时统一为：

```text
could not read 0x<地址>: <上游错误>
```

`read_u16` 多做一步：上游没有 `read_u16`，只提供 `read_bytes`，所以这里读 2 字节后按小端拼成 `u16`。

`write_u16` 只给 `players::write_current_ability` 用，写失败时输出 `could not write 0x<地址>: <上游错误>`。写入只发生在 `connect_writable` 打开的会话里，且上游只允许写堆数据。

宽度不能互换：用 `read_u64` 读 UID 会把后面的字段也读进来，用 `read_u32` 读指针会截断。`upstream.rs` 是上游逐字副本，仍直接调用 `Process` 的方法，不使用这些函数。

## 取值范围校验

CA、PA、`delta` 和读球员时的年龄范围检查放在这里，由 `players` 和 `boost` 共用：

```rust
pub(crate) const ABILITY_MAX: u16 = 200;
pub(crate) const AGE_MAX: u16 = 100;

pub(crate) fn check_ability(value: u16) -> Result<(), String>
pub(crate) fn check_age(age: u16) -> Result<u16, String>
```

- `check_ability`：范围 `1..=200`，用于 CA、PA 和单次 `delta`；
- `check_age`：`age` 是十分之一年，检查 `1.0..=100.0`，通过后返回 `u16`。

`players::read_player` 用 `check_age`（在 `age_in_tenths` 里）检查年龄、用 `check_ability` 检查 CA/PA，并在 `players.rs` 里比较 `CA <= PA`；`boost::validate_boost` 用 `check_ability` 和 `check_age` 检查 `delta` 和四个年度上限，并把整年年龄乘 10 后交给 `check_age`。两个模块共用同一套范围判断，错误信息只说明哪个值超出范围，不再带字段名。

## 重复检测

俱乐部和球队都带对象地址，重复检测放在这里，由两个模块共用：

```rust
pub(crate) fn duplicate(addresses: &[u64]) -> Result<(), String>
```

只接收地址列表：空列表返回 `the address list is empty`，出现第二次的地址返回 `0x... appears more than once`。调用方先把条目 `push` 完，再把地址收集成 `Vec<u64>`，最后调用一次；`human::managed_clubs`、`teams`、`squad` 里收集都走它，不静默去重。

## 测试

只测私有逻辑的单元测试放在源文件旁边的独立文件里，源文件只保留声明：

```text
src/boost.rs              → src/boost/tests.rs
src/players.rs            → src/players/tests.rs
src/bridge.rs             → src/bridge/tests.rs
tools/month-ca/src/watch.rs → tools/month-ca/src/watch/tests.rs
```

```rust
#[cfg(test)]
mod tests;
```

测试文件里的 `super` 仍然指向源文件模块，因此能直接读私有函数和结构体，不需要为了测试放宽公开性。没有放进仓库根目录的 `tests/`，因为那是集成测试，只能访问公开 API，测不到 `age_in_tenths`、`AbilityAges::ceiling` 这类内部逻辑。

## 必要性

- 没有这个文件，每个工具都要自己找进程、自己 `Session::connect`、自己处理错误文本，各工具的代码会逐渐不一致。
- 连接是唯一需要 `ArraySource` 和 `Process` 的地方。把它收在库里，工具就不必直接依赖 `fmlibre-core` / `fmlibre-mem`。
- 固定宽度的读写也放在这里，`human`、`teams`、`players`、`squad` 共用同一套错误文本，不再各写一遍 `map_err`。
- 这里不做扫描、不解析命令行。库负责“连上、读，以及把 CA 写回”。

上游如果以后提供更直接的连接函数，这个文件可以变薄；当前的作用是固定一个入口，而不是锁死实现。
