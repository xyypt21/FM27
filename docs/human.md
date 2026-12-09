# `human.rs`

读取“人类经理（主控）执教的所有俱乐部”，包括青年队和二队。只沿游戏自己的指针走，不扫描俱乐部总表。

函数按“从游戏数据到业务结果”分三层：

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `keeper_clubs` | `Vec<GameObject>` | 训练经理 keeper 列表里直接记录的俱乐部 |
| `club_team_objects` | `Vec<GameObject>` | 一个俱乐部自己的球队 |
| `linked_team_objects` | `Vec<GameObject>` | 俱乐部运营的其他俱乐部的球队，例如 B 队 |
| `managed_clubs` | `Vec<GameObject>` | 人类经理控制的所有俱乐部，含关联俱乐部 |
| `managed_team_uids` | `Vec<u32>` | 人类经理控制的所有球队 UID，含关联球队 |

## `GameObject`

```rust
pub struct GameObject {
    pub uid: u32,
    pub address: u64,
}
```

- `uid`：对象在游戏里的 UID。
- `address`：对象地址，只在当前进程内有效。读球队列表、球员列表时直接用它，省掉按 UID 反查对象的一步。

俱乐部和球队共用一个结构，因为两者都是“有 UID、有地址的游戏对象”。区别只在 UID 的读取位置：

- 俱乐部：`read_u32(address + layout.club.uid)`；
- 球队：`read_u32(address + 0x0C)`，偏移见本文件里的 `TEAM_UID`。

`managed_clubs`、`keeper_clubs` 返回的 `GameObject` 是俱乐部；`club_team_objects`、`linked_team_objects` 返回的是球队。类型相同，靠函数名和上下文区分层级。

## `managed_team_uids`

```rust
pub fn managed_team_uids(session: &Session) -> Result<Vec<u32>, String>
```

遍历 `managed_clubs` 返回的每个俱乐部，再用 `club_team_objects` 读它自己的全部球队，包括青年队，只返回每支球队自己的 UID。关联俱乐部已经在 `managed_clubs` 里补齐，所以二队也只出现一次。

球队 UID 当前 build 位于球队对象 `+0x0C`；每支球队都有自己的值，不保证等于所属俱乐部的 UID。`+0x10` 是同一值的副本；`layout.tactics.team_id` 处的值（`+0x08`）是另一个内部 ID，不是 UID。这些偏移都不在上游 `TeamLayout` 里。

## `managed_clubs`

```rust
pub fn managed_clubs(session: &Session) -> Result<Vec<GameObject>, String>
```

先调用 `keeper_clubs` 读训练经理 keeper 列表里的俱乐部，再沿 `linked_clubs` 补上这些俱乐部运营的青年队、二队等俱乐部，按俱乐部地址去重。单人存档通常先返回一个主俱乐部，后面可能再跟关联俱乐部。

`keeper_clubs` 只读 keeper 列表。球队遍历用它，因为关联球队在遍历时单独处理，避免把关联俱乐部的所有球队和关联球队重复计算。

流程：

```text
session.layout.familiarity
  → session.manager_place(Manager::Training)
  → plugin.base + place.rva
  → 训练经理对象
  → 训练经理 + familiarity.managers 的 begin / end
  → 每个 keeper
  → keeper + familiarity.club
  → 俱乐部对象
  → 俱乐部对象 + layout.club.uid
  → 俱乐部 + layout.club.linked_teams 的关联球队
  → 关联球队所属的俱乐部，去重后继续展开
```

### 训练经理

`FamiliarityLayout` 是上游为“训练经理”维护的 layout，里面有：

- `managers`：训练经理对象里 keeper 列表的位置；
- `club`：每个 keeper 对象里俱乐部指针的位置。

`manager_place(Manager::Training)` 给出训练经理静态指针的 RVA。它是上游按 build profile 定位的，不是我们硬编码的地址。

训练经理本来就是游戏为人类经理保存记录的地方，所以从它出发比“遍历俱乐部再猜哪个是主控”更直接，也更快。

### 读取列表

```rust
let manager = read(session.plugin.base + place.rva)?;
let begin = read(manager + familiarity.managers)?;
let end = read(manager + familiarity.managers + 8)?;
for at in (begin..end).step_by(8) {
    let keeper = read(at)?;
    let address = read(keeper + familiarity.club)?;
    // ...
}
```

keeper 列表是 `(begin, end)` 两个地址，每 8 字节一项。`end < begin` 或长度不是 8 的整数倍时直接报错，避免把无效区间当成空列表。

### keeper 读取失败也整体失败

```rust
let keeper = read(at)?;
let address = read(keeper + familiarity.club)?;
```

正常的主控记录应该指向可读的 keeper 和俱乐部。读取 keeper 或俱乐部指针失败时直接返回 `Err`，而不是跳过：跳过会让调用方拿到不完整的结果却仍然返回成功。严格报错至少能暴露数据与预期不一致。

keeper 列表为空时也返回 `Err`。

### 俱乐部类名

```rust
if class_of(process, &session.plugin, address).as_deref() != Some(mangled("db::CLUB").as_str()) {
    return Err(...);
}
```

`class_of` 从对象开头的 vtable 读出 RTTI 类名，确认 keeper 指向的确实是俱乐部，而不是任意可读对象。读不出类名或类名不对都返回同一个错误。当前 build 的人类俱乐部类名是 `db::CLUB`；这个名称和 layout 一样绑定 build，版本变化时要一起核对。

### UID

```rust
let uid = read_u32(process, address + session.layout.club.uid)?;
```

UID 用于标识俱乐部，下一支工具还会用它检查地址是否失效。同一个俱乐部对象可能通过多条关联关系再次出现，所以按 `address` 去重。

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

`managed_clubs` 用同一份结果得到关联球队所属的俱乐部，再按俱乐部地址去重并继续展开。关联球队本身已经带着地址，`linked_clubs` 再从 `team + layout.team.club` 读回所属俱乐部，不需要额外保存一份俱乐部字段。

## 必要性

上游公开了 `Session::manager_place`、`FamiliarityLayout` 和 `Process::read_u64`，但没有一个公开函数直接返回“人类经理的俱乐部”。剩下的这段就是把这些零件连起来：

```text
静态指针 → 训练经理 → keeper 列表 → keeper 的俱乐部 → UID
  → 关联球队 → 所属俱乐部
```

俱乐部类名校验和关联球队展开是这个项目自己的约束，不是上游 API 的一部分。

如果上游以后公开等价的定向读取，这个文件可以删掉直接调用；在当前版本里，它是必需的一小段连接逻辑。
