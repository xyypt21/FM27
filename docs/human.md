# `human.rs`

读取“人类经理（主控）控制的所有球队”。入口是训练经理的 keeper 记录；从这里找到主控俱乐部，再展开它和关联球队所属俱乐部的全部球队。球员在 [squad.md](squad.md)，球队列表和关联球队的底层读取在 [teams.md](teams.md)。全程只沿游戏自己的指针走，不扫描俱乐部总表。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `managed_teams` | `Vec<Team>` | 人类经理控制的所有球队 |
| `keeper_club` | `u64` | 训练经理 keeper 列表第一个 keeper 记录的俱乐部地址，内部使用 |

## `managed_teams`

```rust
pub fn managed_teams(session: &Session) -> Result<Vec<Team>, String>
```

先取训练经理 keeper 列表里第一个 keeper 记录的俱乐部，再读这个俱乐部运营的关联球队所属的俱乐部：

- 第一个 keeper 记录的俱乐部，例如主控俱乐部 `899`；
- 关联球队（例如 B 队）所属的俱乐部，例如 `876841`。

俱乐部地址只在模块内部使用，不再对外提供 `Club` 类型。合并后的俱乐部列表先检测重复，再用 [teams.md](teams.md) 的 `team_addresses` 读每个俱乐部的 `layout.club.teams` 列表。每支球队通过 `read_team` 读出 UID，最后对球队地址再检测一次重复。

流程：

```text
session.layout.familiarity
  → session.manager_place(Manager::Training)
  → plugin.base + place.rva
  → 训练经理对象
  → 训练经理 + familiarity.managers 的 begin
  → 第一个 keeper
  → keeper + familiarity.club
  → 主控俱乐部地址
  → linked_clubs 取关联球队所属的俱乐部
  → 重复俱乐部报错
  → 每个俱乐部 + layout.club.teams
  → team_addresses 校验 db::TEAM
  → read_team 读出球队 UID
  → 重复球队报错
```

## `keeper_club`

```rust
fn keeper_club(session: &Session) -> Result<u64, String>
```

只读训练经理 keeper 列表里第一个 keeper 记录的俱乐部地址，不含关联球队所属的俱乐部。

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

`keeper_club` 调用 [teams.md](teams.md) 的 `check_club`，确认 keeper 指向的确实是 `db::CLUB`，而不是任意可读对象。`class_of` 从对象开头的 vtable 读出 RTTI 类名；读不出类名或类名不对都返回 `the club at ... is not a club`。当前 build 的人类俱乐部类名是 `db::CLUB`；这个名称和 layout 一样绑定 build，版本变化时要一起核对。

### 地址

俱乐部对象只用地址标识：同一个俱乐部对象可能通过多条关联关系再次出现，第二次出现时直接报错，不静默去重。地址只在当前进程内有效；工具如果要跨进程保存，只应保存俱乐部 UID，不能保存这个地址。

这里不读 `layout.club.uid`。需要俱乐部 UID 的调用方可以按 `address + layout.club.uid` 自行读取；库内部只关心对象地址。

## 必要性

上游公开了 `Session::manager_place`、`FamiliarityLayout` 和 `Process::read_u64`，但没有一个公开函数直接返回“人类经理控制的俱乐部和球队”。剩下的这段就是把这些零件连起来：

```text
静态指针 → 训练经理 → keeper 列表的 begin → 第一个 keeper 的俱乐部 → 关联球队所属的俱乐部 → 每个俱乐部的球队
```

俱乐部类名校验、关联球队展开和重复检测是这个项目自己的约束，不是上游 API 的一部分。

如果上游以后公开等价的定向读取，这个文件可以删掉直接调用；在当前版本里，它是必需的一小段连接逻辑。
