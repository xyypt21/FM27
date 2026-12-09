# `teams.rs`

球队相关读取：俱乐部自己的球队、关联球队、球队所属俱乐部，以及球队 UID。哪些球队归人类经理控制由 [human.md](human.md) 的 `managed_teams` 决定；这里只处理球队对象本身。

俱乐部和球队都用 [human.md](human.md) 里的 `GameObject` 表示，区别只在 UID 的读取位置：俱乐部读 `layout.club.uid`，球队读本文件的 `TEAM_UID`。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `managed_team_uids` | `Vec<u32>` | 人类经理控制的所有球队 UID |
| `managed_clubs` | `Vec<GameObject>` | 这些球队所属的俱乐部，去重 |
| `team_club` | `GameObject` | 一支球队所属的俱乐部 |
| `club_team_objects` | `Vec<GameObject>` | 一个俱乐部自己的球队，内部使用 |
| `linked_team_objects` | `Vec<GameObject>` | 俱乐部运营的其他俱乐部的球队，内部使用 |

## `managed_team_uids`

```rust
pub fn managed_team_uids(session: &Session) -> Result<Vec<u32>, String>
```

直接取 `managed_teams` 返回的球队 UID。

球队 UID 当前 build 位于球队对象 `+0x0C`；每支球队都有自己的值，不保证等于所属俱乐部的 UID。`+0x10` 是同一值的副本；`layout.tactics.team_id` 处的值（`+0x08`）是另一个内部 ID，不是 UID。这些偏移都不在上游 `TeamLayout` 里。

## `managed_clubs`

```rust
pub fn managed_clubs(session: &Session) -> Result<Vec<GameObject>, String>
```

对 `managed_teams` 返回的每支球队调用 `team_club`，再按俱乐部地址去重。两支球队属于同一个俱乐部时只返回一次。

## `team_club`

```rust
pub fn team_club(session: &Session, team: &GameObject) -> Result<GameObject, String>
```

读 `team.address + layout.team.club` 处的俱乐部指针，再用 [human.md](human.md) 的 `read_club` 校验类名并读出俱乐部 UID。

## `club_team_objects`

```rust
pub(crate) fn club_team_objects(session: &Session, club: &GameObject) -> Result<Vec<GameObject>, String>
```

读俱乐部对象自己的球队列表，并给每支球队读出 `TEAM_UID`，返回球队对象。

```rust
let list = PointerList::read(process, club.address + c.teams)
    .map_err(|error| error.to_string())?
    .ok_or_else(|| format!("club {}: its teams list is not a valid list", club.uid))?;
```

`PointerList::read` 返回 `Result<Option<PointerList>, MoveError>`：`Err` 是内存读不出，`Ok(None)` 是头部内容不构成合法列表。两种都按错误处理，不再把 `None` 当作空球队列表。

然后逐支校验并读取：

```rust
for team in list.elements(process)? {
    if read_u64(process, team + t.club)? != club.address { ... }
    teams.push(read_team(session, team)?);
}
```

每个球队都必须指回这个俱乐部。即使列表里混入别的指针，也能在读名单之前停下来。不再回读俱乐部的 UID，也不再限制球队数量。

## `linked_team_objects`

```rust
pub(crate) fn linked_team_objects(session: &Session, club: &GameObject) -> Result<Vec<GameObject>, String>
```

读俱乐部对象里的关联球队列表，返回其他俱乐部运营、但由该俱乐部控制的高级球队，例如 B 队。`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。

这个列表只是指针，可能包含当前俱乐部自己的球队、失效对象或重复项，所以每条都要校验：

```text
team + team.club 是另一个俱乐部
  → team 出现在所属俱乐部自己的球队列表里
```

两项都成立才保留，再按球队地址去重。这样能避免把碰巧可读的指针当成关联球队，进而把无关球员算进名单。

## 必要性

这一层把“球队”从“控制范围”里独立出来：`human.rs` 只回答“控制哪些球队”，本文件提供球队自身的属性和关系，`squad.rs` 再按球队读球员。`fm27-human-club` 只需要 `managed_team_uids`。

球队 UID 的 `+0x0C` 不在上游 `TeamLayout` 里，是当前 build 实机确认的偏移；换 build 时和 `human.rs` 的 `CLUB_CLASS` 一起核对。
