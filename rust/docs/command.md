# `command.rs`

桥的请求类型。它只负责把一行 JSON 反序列化成 `Command`，不读取游戏，也不决定响应格式。

## `Command`

```rust
#[derive(Debug, Deserialize, PartialEq, Eq)]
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
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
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

## 与 `bridge` 的分工

`command.rs` 只描述“请求长什么样”。解析失败的错误文本、命令分发和 `{"ok":...}` 响应都在 [bridge.md](bridge.md)；命令具体做什么在 [handlers.md](handlers.md)。
