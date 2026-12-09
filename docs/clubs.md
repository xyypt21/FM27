# `clubs.rs`

俱乐部对象，以及俱乐部之间的关系。人类经理控制哪些俱乐部由 [human.md](human.md) 的 `managed_clubs` 决定；这里只提供 `Club` 和从关联球队反查俱乐部的 `linked_clubs`。球队本身的读取在 [teams.md](teams.md)，球员在 [squad.md](squad.md)。

| 项 | 返回 | 作用 |
| --- | --- | --- |
| `Club` | — | 俱乐部对象，对应 `db::CLUB` |
| `linked_clubs` | `Vec<Club>` | 关联球队所属的俱乐部，内部使用 |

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

## `linked_clubs`

```rust
pub(crate) fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String>
```

读俱乐部对象里的关联球队列表，返回其他俱乐部运营、但由该俱乐部控制的高级球队所属的俱乐部，例如 B 队。`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。

列表通过 [teams.md](teams.md) 的 `team_addresses` 读取，所以每项已经是 `db::TEAM`。之后每条只做两项处理：

```text
读 team + layout.team.club
  → 跳过当前俱乐部自己的球队
```

不再去对方的球队列表里核对这支球队，也不在这里检测重复；没有关联球队时返回空列表。`human.rs` 的 `managed_clubs` 最后会对合并后的俱乐部列表统一检测重复。

`human.rs` 的 `managed_clubs` 用这个函数展开关联俱乐部，因此它看到的仍然是“俱乐部 → 俱乐部”，不需要处理 `Team`。
