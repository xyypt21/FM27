# `human.rs`

读取“人类经理（主控）控制的所有俱乐部”。一个俱乐部可以有多支球队（第一队、青年队、二队），所以这里只回答“控制哪些俱乐部”，不展开球队，也不读球员。球队在 [teams.md](teams.md)，球员在 [squad.md](squad.md)。全程只沿游戏自己的指针走，不扫描俱乐部总表。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `managed_clubs` | `Vec<Club>` | 人类经理控制的所有俱乐部 |
| `keeper_club` | `Club` | 训练经理 keeper 列表第一个 keeper 记录的俱乐部，内部使用 |
| `linked_clubs` | `Vec<Club>` | 关联球队所属的俱乐部，内部使用 |

## `Club`

```rust
pub struct Club {
    pub address: u64,
}
```

- `address`：俱乐部对象地址，只在当前进程内有效。读球队列表时直接用它，省掉按 UID 反查对象的一步。

俱乐部和球队是两种对象：俱乐部对应 `db::CLUB`，球队对应 `db::TEAM`，由 [teams.md](teams.md) 的 `Team` 表示。俱乐部没有球员列表，球员挂在球队上。

## `managed_clubs`

```rust
pub fn managed_clubs(session: &Session) -> Result<Vec<Club>, String>
```

先取训练经理 keeper 列表里第一个 keeper 记录的俱乐部，再读这个俱乐部运营的关联球队所属的俱乐部：

- 第一个 keeper 记录的俱乐部，例如主控俱乐部 `899`；
- 关联球队（例如 B 队）所属的俱乐部，例如 `876841`。

两类合并；同一个俱乐部出现两次时报错，不静默去重。关联球队只取列表里明确指向的那几支，不会展开成“关联俱乐部名下的所有球队”。

流程：

```text
session.layout.familiarity
  → session.manager_place(Manager::Training)
  → plugin.base + place.rva
  → 训练经理对象
  → 训练经理 + familiarity.managers 的 begin
  → 第一个 keeper
  → keeper + familiarity.club
  → 俱乐部对象
  → 俱乐部自己的关联球队
  → linked_clubs 取关联球队所属的俱乐部
  → 重复俱乐部报错
```

关联球队的读取和校验在本文件的 `linked_clubs`；`managed_clubs` 通过它拿到关联球队所属的俱乐部，不直接处理 `Team`。

## `keeper_club`

```rust
fn keeper_club(session: &Session) -> Result<Club, String>
```

只读训练经理 keeper 列表里第一个 keeper 记录的俱乐部，不含关联球队所属的俱乐部。

### 训练经理

`FamiliarityLayout` 是上游为“训练经理”维护的 layout，里面有：

- `managers`：训练经理对象里 keeper 列表的位置；
- `club`：每个 keeper 对象里俱乐部指针的位置。

`manager_place(Manager::Training)` 给出训练经理静态指针的 RVA。它是上游按 build profile 定位的，不是我们硬编码的地址。

训练经理本来就是游戏为人类经理保存记录的地方，所以从它出发比“遍历俱乐部再猜哪个是主控”更直接，也更快。

### 读取第一个 keeper

```rust
let manager = read(session.plugin.base + place.rva)?;
let begin = read(manager + familiarity.managers)?;
let keeper = read(begin)?;
let address = read(keeper + familiarity.club)?;
```

keeper 列表是 `(begin, end)` 两个地址，每 8 字节一项。正常存档只有一个 human manager，所以只读 `begin` 处的第一个 keeper，不再读 `end`，也不遍历列表。俱乐部能不能读出来由后面的 `db::CLUB` 类名校验判断。

### keeper 读取失败也整体失败

```rust
let keeper = read(begin)?;
let address = read(keeper + familiarity.club)?;
```

正常的主控记录应该指向可读的 keeper 和俱乐部。读取 keeper 或俱乐部指针失败时直接返回 `Err`，而不是跳过：跳过会让调用方拿到不完整的结果却仍然返回成功。严格报错至少能暴露数据与预期不一致。

### 俱乐部类名

```rust
let club_class = mangled(CLUB_CLASS);
if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
    return Err(format!("the club at {address:#x} is not a club"));
}
```

`class_of` 从对象开头的 vtable 读出 RTTI 类名，确认 keeper 指向的确实是俱乐部，而不是任意可读对象。读不出类名或类名不对都返回同一个错误。当前 build 的人类俱乐部类名是 `db::CLUB`；这个名称和 layout 一样绑定 build，版本变化时要一起核对。

`keeper_club` 和 `linked_clubs` 各自做这段检查。关联球队那条路径先确认球队对象是 `db::TEAM`，再读它指向的俱乐部并确认是 `db::CLUB`，类名不对直接报错，不跳过。

### 地址

俱乐部对象只用地址标识：同一个俱乐部对象可能通过多条关联关系再次出现，第二次出现时直接报错，不静默去重。地址只在当前进程内有效；工具如果要跨进程保存，只应保存俱乐部 UID，不能保存这个地址。

这里不读 `layout.club.uid`。需要俱乐部 UID 的调用方可以按 `address + layout.club.uid` 自行读取；库内部只关心对象地址。

## `linked_clubs`

```rust
fn linked_clubs(session: &Session, club: &Club) -> Result<Vec<Club>, String>
```

读俱乐部对象里的关联球队列表，返回其他俱乐部运营、但由该俱乐部控制的高级球队所属的俱乐部，例如 B 队。`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。

列表通过 [teams.md](teams.md) 的 `team_addresses` 读取，所以每项已经是 `db::TEAM`。之后每条读它指向的俱乐部，并确认是 `db::CLUB`：

```text
读 team + layout.team.club
  → 确认是 db::CLUB
```

不排除当前俱乐部自己：如果某个关联球队指回当前俱乐部，结果里会保留它，由 `managed_clubs` 的重复检测报错。也不去对方的球队列表里核对这支球队，不在这里检测重复；没有关联球队时返回空列表。`managed_clubs` 最后会对合并后的俱乐部列表统一检测重复。

`managed_clubs` 用这个函数展开关联俱乐部，因此它看到的仍然是“俱乐部 → 俱乐部”，不需要处理 `Team`。

## 必要性

上游公开了 `Session::manager_place`、`FamiliarityLayout` 和 `Process::read_u64`，但没有一个公开函数直接返回“人类经理控制的俱乐部”。剩下的这段就是把这些零件连起来：

```text
静态指针 → 训练经理 → keeper 列表的 begin → 第一个 keeper 的俱乐部 → 关联球队所属的俱乐部
```

俱乐部类名校验和关联球队展开是这个项目自己的约束，不是上游 API 的一部分。

如果上游以后公开等价的定向读取，这个文件可以删掉直接调用；在当前版本里，它是必需的一小段连接逻辑。
