# `clubs.rs`

俱乐部和球队的定向读取。这里只回答“控制哪个俱乐部”和“俱乐部有哪些球队”，不展开球员；球队和球员的展开在 [human.md](human.md)。

## 对象类型

俱乐部对应 `db::CLUB`，球队对应 `db::TEAM`。两者都只保存对象地址：

```rust
pub(crate) struct Club {
    pub(crate) address: u64,
}

pub(crate) struct Team {
    pub(crate) address: u64,
}
```

地址只在当前游戏进程内有效。

## `keeper_club`

```rust
pub(crate) fn keeper_club(session: &Session) -> Result<Club, String>
```

### 训练经理

`FamiliarityLayout` 是上游为“训练经理”维护的 layout，里面有：

- `managers`：训练经理对象里 keeper 列表的位置；
- `club`：每个 keeper 对象里俱乐部指针的位置。

`manager_place(Manager::Training)` 给出训练经理静态指针的 RVA。它是上游按 build profile 定位的，不是我们硬编码的地址。

训练经理本来就是游戏为人类经理保存记录的地方，所以从它出发比“遍历俱乐部再猜哪个是主控”更直接，也更快。

### 读取第一个 keeper

```rust
let manager = read_u64(process, session.plugin.base + place.rva)?;
let begin = read_u64(process, manager + familiarity.managers)?;
let keeper = read_u64(process, begin)?;
let address = read_u64(process, keeper + familiarity.club)?;
```

keeper 列表是 `(begin, end)` 两个地址，每 8 字节一项。正常存档只有一个 human manager，所以只读 `begin` 处的第一个 keeper，不再读 `end`，也不遍历列表。

读取 keeper 或俱乐部指针失败时直接返回 `Err`，而不是跳过：跳过会让调用方拿到不完整的结果却仍然返回成功。

### 俱乐部类名

```rust
let club_class = mangled(CLUB_CLASS);
if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
    return Err(format!("the club at {address:#x} is not a club"));
}
```

`class_of` 从对象开头的 vtable 读出 RTTI 类名，确认 keeper 指向的确实是俱乐部。读不出类名或类名不对都返回同一个错误。当前 build 的人类俱乐部类名是 `db::CLUB`；这个名称和 layout 一样绑定 build，版本变化时要一起核对。

## `linked_teams`

```rust
pub(crate) fn linked_teams(session: &Session, club: u64) -> Result<Vec<u64>, String>
```

读俱乐部对象里的关联球队列表，直接返回球队地址，例如 B 队。关联球队本身就是 `db::TEAM`，所以这里不需要读取它所属的俱乐部，也不做 `db::CLUB` 校验。

`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。这里不检测重复，也不展开关联球队所属俱乐部的其他球队；合并和重复检测由 `human::managed_teams` 负责。

## `team_addresses`

```rust
pub(crate) fn team_addresses(
    session: &Session,
    club: u64,
    offset: u64,
) -> Result<Vec<u64>, String>
```

读 `club` 在 `offset` 处的球队指针列表，逐项做 `db::TEAM` 类名校验，返回球队对象地址。`layout.club.teams` 和 `layout.club.linked_teams` 都走这个函数，区别只在传入的偏移。

列表头全零时按空列表处理。列表本身不是合法指针列表时返回错误，不静默当作空列表。类名读不出或不对都返回错误，和检查 `db::CLUB` 的方式一致。

## 与 `human.rs` 的分工

```text
clubs.rs
  ├─ keeper_club               训练经理 → 主控俱乐部
  ├─ linked_teams              关联球队
  └─ team_addresses            俱乐部的球队列表

human.rs
  ├─ managed_teams             合并球队并检测重复
  └─ human_team_players        遍历球队 → 球员名单
```

`clubs.rs` 只依赖游戏 layout、`PointerList` 和 `session::read_u64`，不调用 `human.rs`；依赖方向是单向的。
