# `club.rs`

从训练经理读取人类经理控制的俱乐部。这里只回答“控制哪个俱乐部”；关联球队不转换成所属俱乐部，而是由 [teams.md](teams.md) 的 `linked_teams` 直接作为球队返回。球队和球员的展开在 [human.md](human.md)。全程只沿游戏自己的指针走，不扫描俱乐部总表。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `keeper_club` | `Club` | 训练经理 keeper 列表第一个 keeper 记录的俱乐部，内部使用 |

## `Club`

```rust
pub(crate) struct Club {
    pub(crate) address: u64,
}
```

`address` 是俱乐部对象地址，只在当前进程内有效。库不对外公开 `Club`；`human.rs` 只把它当作读球队列表的起点。俱乐部和球队是两种对象：俱乐部对应 `db::CLUB`，球队对应 `db::TEAM`。俱乐部没有球员列表，球员挂在球队上。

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
let manager = read(session.plugin.base + place.rva)?;
let begin = read(manager + familiarity.managers)?;
let keeper = read(begin)?;
let address = read(keeper + familiarity.club)?;
```

keeper 列表是 `(begin, end)` 两个地址，每 8 字节一项。正常存档只有一个 human manager，所以只读 `begin` 处的第一个 keeper，不再读 `end`，也不遍历列表。俱乐部能不能读出来由后面的 `db::CLUB` 类名校验判断。

### 读取失败也整体失败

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

关联球队列表不再走这条校验：它们本身就是 `db::TEAM`，由 `teams::linked_teams` 直接返回，不需要读取或校验所属俱乐部。

## 必要性

上游公开了 `Session::manager_place`、`FamiliarityLayout` 和 `Process::read_u64`，但没有一个公开函数直接返回“人类经理控制的俱乐部”。剩下的这段就是把这些零件连起来：

```text
静态指针 → 训练经理 → keeper 列表的 begin → 第一个 keeper 的俱乐部
```

俱乐部类名校验是这个项目自己的约束，不是上游 API 的一部分。如果上游以后公开等价的定向读取，这个文件可以删掉直接调用。
