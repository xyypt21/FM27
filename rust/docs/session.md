# `session.rs`

游戏连接、游戏状态和底层内存读写。它是最底层模块，不依赖本 crate 的其他文件。

## `GameStatus`

```rust
pub(crate) struct GameStatus {
    pub(crate) game_date: Option<String>,
    pub(crate) loads: Option<u64>,
}
```

`game_date` 格式化成 `YYYY-MM-DD`，`loads` 是游戏自己的存档计数。两项读不到时都是 `None`，不报错。

## `game_status`

```rust
pub(crate) fn game_status(session: &Session) -> GameStatus
```

一次读出日期和存档计数。桥的 `status` 命令会一直轮询它，读档或游戏未加载存档的瞬间不应该让整个进程退出。是否把 `None` 当成错误由调用方决定：Python 的月份监视会继续等待，桥把 `None` 原样交给 Python。

## `connect` 与 `connect_writable`

```rust
pub(crate) fn connect() -> Result<Session, String>
pub(crate) fn connect_writable() -> Result<Session, String>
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

`find_game(None)` 让上游自己找正在运行的 FM27 进程。只读读取用 `connect`；`write_ca` 前用 `connect_writable` 建立读写会话，写完再用 `connect` 切回只读。

`Session::connect` 由上游完成的主要工作：

- 读游戏 build 指纹，找到当前版本的 layout；
- 按 layout 和 profile 定位实体数组；
- 准备后续读取需要的所有位置。

这里没有自己实现这些，是因为它们依赖上游维护的 build profile，重复实现只会跟着版本漂移。

两个选择：

- `Process::open_read` / `open_read_write`：读取只要读权限；写入需要写权限，但上游仍然拒绝写模块代码，只允许写堆数据。
- `ArraySource::ProfileFirst`：有可用的 build profile 就按它定位，缺的部分再搜索。`ScanOnly` 会跳过 profile、全部靠扫描，对这一版没有必要。

失败时统一转成 `String`。调用方只关心“有没有读到”和“为什么没读到”，用不上上游的 `SessionError` 分类。

## 底层读写

```rust
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String>
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String>
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String>
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String>
```

`clubs`、`players` 和 `ability` 都通过这四个函数读内存。上游的 `Process::read_u16` / `read_u32` / `read_u64` 返回 `fmlibre_mem::Error`，每个调用点都写 `map_err` 会很重复，错误格式也容易不一致。这里集中转换，失败时统一为：

```text
could not read 0x<地址>: <上游错误>
```

`read_u16` 多做一步：上游没有 `read_u16`，只提供 `read_bytes`，所以这里读 2 字节后按小端拼成 `u16`。

`write_u16` 只给 `ability::write_player_ability` 用，写失败时输出 `could not write 0x<地址>: <上游错误>`。写入只发生在 `connect_writable` 打开的临时读写会话里，且上游只允许写堆数据；`write_ca` 结束后桥会切回只读会话。

宽度不能互换：用 `read_u64` 读 UID 会把后面的字段也读进来，用 `read_u32` 读指针会截断。`upstream.rs` 是上游逐字副本，仍直接调用 `Process` 的方法，不使用这些函数。
