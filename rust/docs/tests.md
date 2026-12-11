# `tests.rs`

JSON 协议层的测试，对应 `command.rs`、`bridge.rs` 和 `handlers.rs`。这些测试不需要游戏，只验证请求如何解析、非法请求如何响应，以及没有会话时 `status` 和 `players` 的行为。

## 辅助函数

```rust
fn parse(request: serde_json::Value) -> Command
```

把 JSON 值反序列化成 `Command`，解析失败直接让测试失败。

```rust
fn player() -> Player
```

构造一份固定球员，用于 `write_ca` 的解析测试。地址、年龄和能力值都是占位数据，不连接游戏。

## `parses_every_command`

检查 `{"cmd":"status"}` 和 `{"cmd":"players"}` 分别得到 `Command::Status` 和 `Command::Players`。

## `parses_ca_changes`

构造一条完整的 `write_ca` 请求，检查：

- `player` 能反序列化成 `Player`；
- `new_ca` 被正确读取；
- 结果等于 `Command::WriteCa` 和对应的 `CaChange`。

这里不写游戏，也不校验 PA；只验证协议字段能对上。

## `rejects_an_unknown_command`

`{"cmd":"nope"}` 必须解析失败。桥会把解析错误转成 `ok:false`，而不是 panic。

## `reports_an_invalid_request`

把 `not json` 传给 `bridge::run`，会话为空。响应必须是：

- `ok` 为 `false`；
- `error` 是非空字符串。

这保证无效输入不会让桥退出，调用方能收到可读的错误。

## `status_without_a_connection_has_no_date`

`handlers::status(None)` 必须返回：

```json
{"game_date": null, "loads": null}
```

游戏还没连接时，日期和存档计数都不可用，但 `status` 仍然是一个成功响应。

## `reads_require_a_connection`

在没有会话时请求 `players`，响应必须是 `ok:false`。读取命令没有会话就报错，不会返回空名单冒充成功。
