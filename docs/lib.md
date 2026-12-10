# `lib.rs`

`crates/fm27-read` 的库入口。它提供游戏连接、对外类型和 CA 写入；`tools/` 与 `crates/fm27-bridge` 只依赖这个库。

## 文档索引

| 文档 | 内容 |
| --- | --- |
| [bridge.md](bridge.md) | 供 Python 等外部程序使用的 JSON 桥 |
| [club.md](club.md) | 训练经理 → 人类经理控制的俱乐部 |
| [human.md](human.md) | 受控俱乐部和关联球队 → 球队和球员 |
| [players.md](players.md) | 单个球员对象 → 姓名、年龄、CA、PA |
| [teams.md](teams.md) | 球队类型、球队列表和关联球队 |
| [upstream.md](upstream.md) | 上游私有代码的逐字副本、来源与维护检查 |

增长规则不在 Rust 里，见 [../python/docs/boost.md](../python/docs/boost.md)。

## 模块

```rust
mod club;
mod human;
mod players;
mod teams;
mod upstream;
```

| 模块 | 内容 |
| --- | --- |
| `club` | 训练经理 → 人类经理控制的俱乐部 |
| `human` | 受控俱乐部 + 关联球队 → 球队和球员 |
| `players` | 球员对象 → 姓名、年龄、CA、PA |
| `teams` | 球队类型、俱乐部球队列表和关联球队 |
| `upstream` | 上游私有代码的逐字副本，只改公开性 |

调用关系是单向的：

```text
connect / connect_writable
   │
   ▼
managed_teams (human)
   ├─ club::keeper_club ──► 训练经理的第一个 keeper
   ├─ team_addresses ──► PointerList
   └─ linked_teams ──► 关联球队
   │
   ▼
Team { address }
   │
   ▼
human_team_players ──► PointerList + read_player
   │
   ▼
write_player_ability ──► 校验 PA 后写回
```

`club` 从训练经理的 keeper 列表得到主控俱乐部；`human` 合并俱乐部自己的球队和关联球队，返回 `Team`，再遍历这些球队读球员。`teams` 提供球队列表和关联球队的底层读取。`players` 负责单个球员的字段读取；`lib.rs` 负责 CA 写回；`upstream` 只提供上游代码，不包含本仓库的业务组合。增长规则由 Python 计算，Rust 只提供名单和写入原语。

对外只导出结果和写回操作，不导出内部结构：

```rust
pub use fmlibre_core::Session;

pub use human::{human_team_players, managed_teams};
pub use players::Player;
pub use teams::Team;

pub struct GameStatus { ... }
pub fn game_status(session: &Session) -> GameStatus
pub fn write_player_ability(session: &Session, player: &Player, new_ca: u16) -> Result<(), String>
```

这样工具看到的是“球队”和“球员”，不是偏移、指针列表或游戏对象地址。以后内部换实现，工具的代码不用跟着改。

`Session` 是上游的会话类型。CLI 不需要直接写它的名字；桥要把会话保存在自己的进程里，所以要能引用这个类型，又不必直接依赖 `fmlibre-core`。

JSON 桥是独立 crate `crates/fm27-bridge`，只通过这里的公开 API 读取名单、状态和写回 CA。库只为 `Player` 的 `Deserialize` 依赖 `serde`，桥直接把 JSON 里的 `player` 反序列化成 `Player`；其他字段仍由桥自己解析。具体协议见 [bridge.md](bridge.md)。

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

日期和存档计数读不到时返回 `None`，不报错。桥的 `status` 命令会一直轮询这个函数，读档或游戏未加载存档的瞬间不应该让整个进程退出。是否把 `None` 当成错误由调用方决定：Python 的月份监视会继续等待，桥把 `None` 原样交给 Python。

`writable` 来自 `session.process.can_write()`。桥让调用方在 `connect` 时选择只读或读写；这里只报告实际拿到的权限。

## CA 写入

`write_player_ability` 直接定义在 `lib.rs`，和 `write_u16`、`check_ability` 放在一起，供桥使用：

```rust
pub fn write_player_ability(
    session: &Session,
    player: &Player,
    new_ca: u16,
) -> Result<(), String>
```

用 `Player` 里读到的地址和人员区块偏移定位字段：`player.address` 是对象地址，`player.kind` 是偏移，`None` 表示灰人。写入按顺序做四步：

1. 确认会话有写权限，`new_ca` 在 `1..=200`；
2. 用 `player.kind` 选择人员区块偏移，`None` 表示灰人；
3. 读 PA，`new_ca` 不能高于 PA；
4. 写入后回读，必须等于 `new_ca`。

任一步失败都返回 `Err`，不写入或不做第二次尝试。PA 检查是最后一道保险：即使 Python 的增长规则算错，也不会把 CA 写到 PA 以上。PA 仍在写入前重新读取，不用 `player.potential_ability`，避免预览后 PA 变化。

CLI 的计划和写入在同一次进程里完成，地址不会过期。桥的地址由 Python 保存，写入前 Python 会比较游戏日期和存档计数，跨月或读档会要求重新预览。写入本身不校验 UID、旧 CA，也不再重新读 RTTI 类名；预览和写入通常在同一个界面流程里，间隔很短。

CA 位于人员区块之前，`p.at` 不会给它加 `shift`，所以普通球员和球员兼教练的 CA 地址规则相同。写入要求 `session` 由 `connect_writable` 打开；只读会话会直接报错。

## 读取函数

```rust
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String>
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String>
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String>
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String>
```

`club`、`human`、`teams`、`players` 都通过这三个读取函数读内存。上游的 `Process::read_u16` / `read_u32` / `read_u64` 返回 `fmlibre_mem::Error`，每个调用点都写 `map_err` 会很重复，错误格式也容易不一致。这里集中转换，失败时统一为：

```text
could not read 0x<地址>: <上游错误>
```

`read_u16` 多做一步：上游没有 `read_u16`，只提供 `read_bytes`，所以这里读 2 字节后按小端拼成 `u16`。

`write_u16` 只给 `write_player_ability` 用，写失败时输出 `could not write 0x<地址>: <上游错误>`。写入只发生在 `connect_writable` 打开的会话里，且上游只允许写堆数据。

宽度不能互换：用 `read_u64` 读 UID 会把后面的字段也读进来，用 `read_u32` 读指针会截断。`upstream.rs` 是上游逐字副本，仍直接调用 `Process` 的方法，不使用这些函数。

## 取值范围校验

CA、PA 和读球员时的年龄范围检查放在这里，由 `players` 使用：

```rust
pub(crate) const ABILITY_MAX: u16 = 200;
pub(crate) const AGE_MAX: u16 = 100;

pub(crate) fn check_ability(value: u16) -> Result<(), String>
pub(crate) fn check_age(age: u16) -> Result<u16, String>
```

- `check_ability`：范围 `1..=200`，用于 CA、PA 和写回的新 CA；
- `check_age`：`age` 是十分之一年，检查 `1.0..=100.0`，通过后返回 `u16`。

`players::read_player` 用 `check_age`（在 `age_in_tenths` 里）检查年龄、用 `check_ability` 检查 CA/PA，并在 `players.rs` 里比较 `CA <= PA`；`write_player_ability` 用 `check_ability` 检查新 CA，并读取 PA 拒绝高于 PA 的写入。增长规则里的年龄档和 `delta` 校验已经移到 Python，见 [../python/docs/boost.md](../python/docs/boost.md)。

## 重复检测

俱乐部、球队和球员 UID 都需要检查重复，重复检测放在这里，由多个模块共用：

```rust
pub(crate) fn duplicate(values: &[u64]) -> Result<(), String>
```

只接收 `u64`：空列表返回 `the list is empty`，出现第二次的值返回 `0x... appears more than once`。球员 UID 是 `u32`，调用前用 `u64::from` 转成 `u64`。调用方先把条目收集完，最后调用一次；`human::managed_teams` 和 `human::human_team_players` 里收集都走它，不静默去重。

## 测试

只测私有逻辑的单元测试放在源文件旁边的独立文件里，源文件只保留声明：

```text
crates/fm27-read/src/tests.rs       fm27-read 的单元测试（对应 lib.rs 和 players.rs）
crates/fm27-bridge/src/tests.rs     fm27-bridge 的协议测试（对应 command.rs、bridge.rs 和 handlers.rs）
python/tests/                     不需要游戏的 Python 测试
```

```rust
#[cfg(test)]
mod tests;
```

`fm27-read` 和 `fm27-bridge` 的测试都放在各自 crate 的 `src/tests.rs`，对应 crate 根模块的 `mod tests;`。为了从测试模块访问内部函数，`fm27-read` 的 `age_in_tenths`、`validate_abilities` 和 `fm27-bridge` 的 `Command`、`run`、`status` 等声明为 `pub(crate)`，仍然不对外公开。测试文件里的 `crate` 指向 crate 根，因此能访问同 crate 的内部项。没有放进仓库根目录的 `tests/`，因为那是集成测试，只能访问公开 API，测不到这些内部逻辑。增长规则的测试在 Python 里，见 `python/tests/test_boost.py`。

## 必要性

- 没有这个文件，每个工具都要自己找进程、自己 `Session::connect`、自己处理错误文本，各工具的代码会逐渐不一致。
- 连接是唯一需要 `ArraySource` 和 `Process` 的地方。把它收在库里，工具就不必直接依赖 `fmlibre-core` / `fmlibre-mem`。
- 固定宽度的读写也放在这里，`club`、`human`、`teams`、`players` 共用同一套错误文本，不再各写一遍 `map_err`。
- 这里不做扫描、不解析命令行。库负责“连上、读，以及把 CA 写回”。

上游如果以后提供更直接的连接函数，这个文件可以变薄；当前的作用是固定一个入口，而不是锁死实现。
