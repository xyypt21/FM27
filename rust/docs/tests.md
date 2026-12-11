# `tests.rs`

不需要游戏的测试。前半部分覆盖 `protocol.rs` 和 `bridge.rs` 的协议行为，后半部分覆盖 `human.rs`、`ability.rs` 和 `players.rs` 的纯逻辑。

## 辅助函数

```rust
fn parse(request: serde_json::Value) -> Command
```

把 JSON 值反序列化成 `Command`，解析失败直接让测试失败。

```rust
fn player() -> Player
```

构造一份固定球员，用于 `write_ca` 的解析测试。地址、年龄和能力值都是占位数据，不连接游戏。

```rust
fn date(year: u16, month: u8, day: u8) -> FmDate
```

构造上游的 `FmDate`，用于年龄计算测试。

## 协议测试

### `parses_every_command`

检查 `{"cmd":"status"}` 和 `{"cmd":"players"}` 分别得到 `Command::Status` 和 `Command::Players`。

### `parses_ca_changes`

构造一条完整的 `write_ca` 请求，检查：

- `player` 能反序列化成 `Player`；
- `new_ca` 被正确读取；
- 结果等于 `Command::WriteCa` 和对应的 `CaChange`。

这里不写游戏，也不校验 PA；只验证协议字段能对上。

### `rejects_an_unknown_command`

`{"cmd":"nope"}` 必须解析失败。桥会把解析错误转成 `ok:false`，而不是 panic。

### `reports_an_invalid_request`

把 `not json` 传给 `bridge::run`，会话为空。响应必须是：

- `ok` 为 `false`；
- `error` 是非空字符串。

这保证无效输入不会让桥退出，调用方能收到可读的错误。

### `status_without_a_connection_has_no_date`

`protocol::status(None)` 必须返回：

```json
{"game_date": null, "loads": null}
```

游戏还没连接时，日期和存档计数都不可用，但 `status` 仍然是一个成功响应。

### `reads_require_a_connection`

在没有会话时请求 `players`，响应必须是 `ok:false`。读取命令没有会话就报错，不会返回空名单冒充成功。

## 重复检测

`duplicate` 的三个用例：

- `rejects_an_empty_list`：空列表返回 `the list is empty`；
- `describes_a_repeated_value_in_hexadecimal`：重复值用十六进制写进错误文本；
- `accepts_unique_values`：全部唯一时返回 `Ok(())`。

俱乐部地址、球队地址和球员 UID 都依赖这套检测，所以错误文本也固定下来。

## 年龄计算

### `counts_fractional_years_to_one_decimal`

检查整岁和不足一年的部分：

- 生日当天正好 23.0 岁；
- 半年前出生是 23.4 岁；
- 差一天满 23 岁时是 22.9 岁，不会错误进位。

### `truncates_to_one_decimal`

检查小数部分按 365 天折算并截断，不四舍五入：

- 1 天和 36 天都还是 `.0`；
- 37 天开始进入 `.1`。

### `uses_365_days_per_year`

跨多年时仍按每年 365 天累计，闰年不额外加一天。

### `accepts_ages_from_one_to_one_hundred`

检查年龄边界：

- 1.0 岁通过；
- 0.9 岁报错；
- 100.0 岁通过；
- 101.0 岁报错；
- 出生日期晚于游戏日期报错。

### `clamps_february_29_in_non_leap_years`

2 月 29 日出生的人在非闰年按 2 月 28 日计算生日，不会构造不存在的日期。

## 能力校验

`accepts_abilities_from_one_to_two_hundred` 检查 `validate_abilities`：

- CA 和 PA 都必须在 `1..=200`；
- `0` 和 `201` 都报错；
- CA 高于 PA 时报错。

这些测试覆盖 `ability.rs`、`human.rs` 和 `players.rs` 的纯逻辑，实际读取和写入仍需要游戏验证。
