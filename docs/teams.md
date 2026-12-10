# `teams.rs`

球队相关读取：球队类型、俱乐部的球队列表、关联球队，以及球队自己的 UID。人类经理最终控制哪些球队由 [human.md](human.md) 的 `managed_teams` 决定；这里提供它需要的底层函数，不决定控制范围。

俱乐部和球队是两种对象：俱乐部对应 `db::CLUB`，球队是本文件的 `Team`，对应 `db::TEAM`。俱乐部地址只作为函数参数和返回值使用，不再单独定义公开类型。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `read_team` | `Team` | 从球队对象地址读 UID，内部使用 |
| `team_addresses` | `Vec<u64>` | 一个俱乐部某个球队列表里的球队地址，内部使用 |
| `linked_clubs` | `Vec<u64>` | 关联球队所属的俱乐部地址，内部使用 |
| `check_club` | `()` | 确认地址上的对象是 `db::CLUB`，内部使用 |

## `Team`

```rust
pub struct Team {
    pub uid: u32,
    pub address: u64,
}
```

- `uid`：球队在游戏里的 UID。上游 `TeamLayout` 没有这个字段，是本项目为 `human-club` 额外读取的。
- `address`：球队对象地址，只在当前进程内有效。

球队属于哪个俱乐部由 [human.md](human.md) 在读取时确定，不存进 `Team`。球队 UID 当前 build 位于球队对象 `+0x0C`；每支球队都有自己的值，不保证等于所属俱乐部的 UID。`+0x10` 是同一值的副本；`layout.tactics.team_id` 处的值（`+0x08`）是另一个内部 ID，不是 UID。这些偏移都不在上游 `TeamLayout` 里。

## `read_team`

```rust
pub(crate) fn read_team(session: &Session, address: u64) -> Result<Team, String>
```

从 `address + TEAM_UID` 读出 2 字节 UID，和地址一起组装成 `Team`。读取失败时把地址和上游错误一起返回，不跳过这支球队。

## `team_addresses`

```rust
pub(crate) fn team_addresses(
    session: &Session,
    club: u64,
    offset: u64,
) -> Result<Vec<u64>, String>
```

读 `club` 在 `offset` 处的球队指针列表，逐项做 `db::TEAM` 类名校验，返回球队对象地址。`layout.club.teams` 和 `layout.club.linked_teams` 都走这个函数，区别只在传入的偏移。

列表头全零时按空列表处理。列表本身不是合法指针列表时返回错误，不静默当作空列表。

```rust
let team_class = mangled(TEAM_CLASS);
if class_of(process, &session.plugin, team).as_deref() != Some(team_class.as_str()) {
    return Err(format!("the team at {team:#x} is not a team"));
}
```

类名读不出或不对都返回错误，和 [human.md](human.md) 检查 `db::CLUB` 的方式一致。这个名称和 layout 一样绑定 build，版本变化时要一起核对。

## `linked_clubs`

```rust
pub(crate) fn linked_clubs(session: &Session, club: u64) -> Result<Vec<u64>, String>
```

读俱乐部对象里的关联球队列表，返回其他俱乐部运营、但由该俱乐部控制的高级球队所属的俱乐部地址，例如 B 队。`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。

列表通过 `team_addresses` 读取，所以每项已经是 `db::TEAM`。之后每条读它指向的俱乐部，并用 `check_club` 确认是 `db::CLUB`：

```text
读 team + layout.team.club
  → 确认是 db::CLUB
```

读不到球队的俱乐部指针时跳过这一项；类名不对仍然报错，不跳过。不排除当前俱乐部自己：如果某个关联球队指回当前俱乐部，结果里会保留它，由 `managed_teams` 的重复检测报错。这里不检测重复，也不展开对方俱乐部的球队；返回的俱乐部地址交给 `managed_teams` 统一展开。

## `check_club`

```rust
pub(crate) fn check_club(session: &Session, address: u64) -> Result<(), String>
```

用 RTTI 类名确认 `address` 上是 `db::CLUB`。`keeper_club` 和 `linked_clubs` 都用它，错误统一为 `the club at ... is not a club`。

## 与 `human.rs` 的分工

```text
human.rs
  └─ managed_teams
       ├─ keeper_club          训练经理 → 主控俱乐部
       ├─ teams::linked_clubs  关联球队 → 关联俱乐部
       ├─ teams::team_addresses 俱乐部 → 球队地址列表
       └─ teams::read_team     球队地址 → Team（含 UID）
```

`teams.rs` 只依赖游戏 layout、`PointerList` 和固定宽度读取，不调用 `human.rs`；依赖方向是单向的。`fm27-human-club` 调用 `managed_teams`，自己输出每支球队的 UID。
