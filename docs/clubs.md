# `clubs.rs`

俱乐部对象。人类经理控制哪些俱乐部、关联球队所属的俱乐部由 [human.md](human.md) 处理；这里只提供 `Club`。球队本身的读取在 [teams.md](teams.md)，球员在 [squad.md](squad.md)。

| 项 | 返回 | 作用 |
| --- | --- | --- |
| `Club` | — | 俱乐部对象，对应 `db::CLUB` |

## `Club`

```rust
pub struct Club {
    pub address: u64,
}
```

- `address`：俱乐部对象地址，只在当前进程内有效。读球队列表时直接用它，省掉按 UID 反查对象的一步。

俱乐部和球队是两种对象：俱乐部对应 `db::CLUB`，球队对应 `db::TEAM`，由 [teams.md](teams.md) 的 `Team` 表示。俱乐部没有球员列表，球员挂在球队上。

俱乐部对象只用地址标识：同一个俱乐部对象可能通过多条关联关系再次出现，第二次出现时直接报错，不静默去重。地址只在当前进程内有效；工具如果要跨进程保存，只应保存俱乐部 UID，不能保存这个地址。

这里不读 `layout.club.uid`。需要俱乐部 UID 的调用方可以按 `address + layout.club.uid` 自行读取；库内部只关心对象地址。
