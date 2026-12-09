# `teams.rs`

球队相关读取：俱乐部自己的球队、关联球队，以及球队自己的 UID 和所属俱乐部。人类经理控制哪些俱乐部由 [human.md](human.md) 的 `managed_clubs` 决定；这里把每个俱乐部展开成球队。

俱乐部和球队是两种对象：俱乐部是 [human.md](human.md) 里的 `Club`，对应 `db::CLUB`；球队是本文件的 `Team`，对应 `db::TEAM`。球队属于哪个俱乐部由读取它的函数确定，`Team` 本身只保留 UID 和地址。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `managed_teams` | `Vec<Team>` | 受控俱乐部下面的所有球队，crate 内使用 |
| `managed_team_uids` | `Vec<u32>` | 这些球队的 UID |
| `club_team_objects` | `Vec<Team>` | 一个俱乐部自己的球队，内部使用 |
| `linked_team_objects` | `Vec<Team>` | 俱乐部运营的其他俱乐部的球队，内部使用 |
| `linked_clubs` | `Vec<Club>` | 关联球队所属的俱乐部，内部使用 |

## `Team`

```rust
pub struct Team {
    pub uid: u32,
    pub address: u64,
}
```

- `uid`：球队在游戏里的 UID。上游 `TeamLayout` 没有这个字段，是本项目为 `human-club` 额外读取的。
- `address`：球队对象地址，只在当前进程内有效。

球队的所属俱乐部和它在列表里的下标都只在读取过程中使用，不存进 `Team`。

球队 UID 当前 build 位于球队对象 `+0x0C`；每支球队都有自己的值，不保证等于所属俱乐部的 UID。`+0x10` 是同一值的副本；`layout.tactics.team_id` 处的值（`+0x08`）是另一个内部 ID，不是 UID。这些偏移都不在上游 `TeamLayout` 里。

读取球队时先按 RTTI 类名确认对象是 `db::TEAM`，再读 UID：

```rust
if class_of(process, &session.plugin, address).as_deref() != Some(mangled("db::TEAM").as_str()) {
    return Err(format!("the team at {address:#x} is not a team"));
}
```

类名读不出或不对都返回错误，和 `human.rs` 检查 `db::CLUB` 的方式一致。这个名称和 layout 一样绑定 build，版本变化时要一起核对。

## `managed_teams`

```rust
pub(crate) fn managed_teams(session: &Session) -> Result<Vec<Team>, String>
```

遍历 `managed_clubs` 返回的每个俱乐部，读它自己的 `teams` 列表；同一支球队出现两次时报错。

这里不需要再单独读关联球队：关联球队所属的俱乐部已经包含在 `managed_clubs` 里，它的 `teams` 列表本来就有那支球队。

## `managed_team_uids`

```rust
pub fn managed_team_uids(session: &Session) -> Result<Vec<u32>, String>
```

直接取 `managed_teams` 返回的球队 UID。`fm27-human-club` 只需要这个函数。

## `club_team_objects`

```rust
pub(crate) fn club_team_objects(session: &Session, club: &Club) -> Result<Vec<Team>, String>
```

读俱乐部对象自己的球队列表，并给每支球队读出 `TEAM_UID`，返回球队对象。

```rust
let list = PointerList::read(process, club.address + c.teams)
    .map_err(|error| error.to_string())?
    .ok_or_else(|| format!("club {:#x}: its teams list is not a valid list", club.address))?;
```

`PointerList::read` 返回 `Result<Option<PointerList>, MoveError>`：`Err` 是内存读不出，`Ok(None)` 是头部内容不构成合法列表。两种都按错误处理，不再把 `None` 当作空球队列表。

然后逐支校验并读取：

```rust
for team in list.elements(process)?.into_iter() {
    if read_u64(process, team + t.club)? != club.address { ... }
    teams.push(read_team(session, team)?);
}
```

每个球队都必须指回这个俱乐部。即使列表里混入别的指针，也能在读名单之前停下来。不再回读俱乐部的 UID，也不再限制球队数量。

## `linked_team_objects`

```rust
pub(crate) fn linked_team_objects(session: &Session, club: &Club) -> Result<Vec<Team>, String>
```

读俱乐部对象里的关联球队列表，返回其他俱乐部运营、但由该俱乐部控制的高级球队，例如 B 队。`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。

这个列表只是指针，可能包含当前俱乐部自己的球队、失效对象或重复项，所以每条都要校验：

```text
team + team.club 是另一个俱乐部
  → team 出现在所属俱乐部自己的球队列表里
```

两项都成立才保留；同一支球队出现两次时报错。这样能避免把碰巧可读的指针当成关联球队，进而把无关球员算进名单。

这里不单独做 `db::CLUB` 类名校验；所属俱乐部是否真的可读，由 `club_team_objects` 的球队列表和归属校验兜底。

## `linked_clubs`

```rust
pub(crate) fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String>
```

把 `linked_team_objects` 的校验结果映射成俱乐部：

```rust
for team in linked_team_objects(session, club)? {
    let address = read_u64(process, team.address + session.layout.team.club)?;
    clubs.push(Club { address });
}
```

`human.rs` 的 `managed_clubs` 用这个函数展开关联俱乐部，因此它看到的仍然是“俱乐部 → 俱乐部”，不需要处理 `Team`。球队指针、归属和重复校验都留在本文件。

## 必要性

这一层把“控制哪些俱乐部”和“俱乐部有哪些球队”分开：

```text
managed_clubs       人类经理控制的俱乐部
linked_clubs        关联球队所属的俱乐部
club_team_objects   俱乐部自己的球队列表
managed_teams       展开后的全部球队
```

`human.rs` 只回答“控制哪些俱乐部”，本文件提供球队自身的属性和归属，`squad.rs` 再按球队读球员。`fm27-human-club` 只需要 `managed_team_uids`。

球队 UID 的 `+0x0C` 不在上游 `TeamLayout` 里，是当前 build 实机确认的偏移；换 build 时和 `human.rs` 的 `CLUB_CLASS` 一起核对。
