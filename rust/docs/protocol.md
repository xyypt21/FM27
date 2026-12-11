# `protocol.rs`

桥的请求类型、三个命令的处理和统一响应封装。它把读取层的结果转换成 JSON，再由 `bridge.rs` 写回标准输出。

## `Command`

```rust
#[serde(tag = "cmd", rename_all = "snake_case")]
pub(crate) enum Command {
    Status,
    Players,
    WriteCa { changes: Vec<CaChange> },
}
```

`serde` 用 `cmd` 字段区分命令：

| `cmd` | 对应变体 | 字段 |
| --- | --- | --- |
| `status` | `Command::Status` | 无 |
| `players` | `Command::Players` | 无 |
| `write_ca` | `Command::WriteCa` | `changes` |

`rename_all = "snake_case"` 把 Rust 的 `WriteCa` 映射成 JSON 里的 `write_ca`。未知的 `cmd`、缺少 `changes` 或字段类型不对时，反序列化直接失败，由 `bridge::run` 返回 `ok:false`。

## `CaChange`

```rust
pub(crate) struct CaChange {
    pub(crate) player: Player,
    pub(crate) new_ca: u16,
}
```

每条写入带一份完整的球员读取结果和新的 CA：

- `player` 直接反序列化成 `players::Player`，字段与 `players` 命令返回的一致；
- `new_ca` 是调用方算好的目标 CA，桥不再重新计算增长；
- `Clone` 和 `PartialEq` 主要方便测试和构造请求。

桥写 CA 时实际只用到 `address`、`kind` 和 `potential_ability`，保留完整 `Player` 是为了协议稳定：以后增加字段时不必改动 `write_ca` 的结构。

## `parse`

```rust
pub(crate) fn parse(request: &str) -> Result<Command, Value>
```

把一行请求解析成 `Command`。格式不对时直接返回 `failure` 生成的错误响应，`bridge::run` 原样写回，不会 panic，也不会退出主循环。

## `status`

```rust
pub(crate) fn status(session: &Session) -> Value
```

调用 `session::game_status`，把日期和存档计数原样放进响应。日期读不到时是 `null`，不报错，因为桥需要继续轮询等待游戏加载存档。

## `players`

```rust
pub(crate) fn players(session: &Session) -> Result<Value, String>
```

调用 `human::human_team_players` 读取人类经理控制的所有球队，返回：

```json
{"players": [...]}
```

每名球员按 UID 只出现一次；重复或读取失败由读取层返回错误，这里直接向上传。灰人不会进入结果。

## `write_ca`

```rust
pub(crate) fn write_ca(session: &Session, changes: Vec<CaChange>) -> Result<Value, String>
```

逐条调用 `ability::write_player_ability`，把结果分成两组：

```json
{
  "written": [{"uid": 33082938, "new_ca": 134}],
  "failed": [{"uid": 1, "reason": "player 1: new CA 205 is higher than PA 180"}]
}
```

- 单条成功放进 `written`，记录 UID 和新 CA；
- 单条失败放进 `failed`，记录 UID 和原因；
- 一条失败不影响后面的条目；
- 整个函数始终返回 `Ok`，调用方必须检查 `failed`。

这样 Python 可以在一个月里写入多人，同时看到哪些球员没有写成，不会因为一名球员失败而丢掉其他写入结果。PA 上限和回读确认都在 `write_player_ability` 内部完成。

## 响应封装

```rust
pub(crate) fn success(data: Value) -> Value
pub(crate) fn failure(message: impl Into<String>) -> Value
```

`success` 生成 `{"ok":true,"data":...}`，`failure` 生成 `{"ok":false,"error":"..."}`。
