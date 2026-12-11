# `handlers.rs`

`status`、`players` 和 `write_ca` 三个命令的处理。它把读取层的结果转换成 JSON 数据，再由 `bridge` 包成统一响应。

## `status`

```rust
pub(crate) fn status(session: Option<&Session>) -> Value
```

没有会话时返回：

```json
{"game_date": null, "loads": null}
```

有会话时调用 `core::game_status`，把日期和存档计数原样放进响应。日期读不到时仍然是 `null`，不报错，因为桥需要继续轮询等待游戏加载存档。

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

逐条调用 `core::write_player_ability`，把结果分成两组：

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
