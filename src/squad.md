# `squad.rs`

从人类经理执教的俱乐部出发，读出其第一支球队的球员，整理成可以直接显示的行。

## `SquadPlayer`

```rust
pub struct SquadPlayer {
    pub name: String,
    pub uid: u32,
    pub age: Option<u16>,
    pub current_ability: u16,
    pub potential_ability: i16,
}
```

- `name`：名和姓用空格连接。两者都没有时退回 `UID <uid>`。
- `age`：按游戏当前日期算出的整岁；生日或游戏日期缺失时为 `None`。
- `potential_ability` 为负数时表示潜力是一个范围。

这是给工具用的输出类型，不是内存布局，所以字段顺序和命名按显示需要来。

## `human_team_players`

```rust
pub fn human_team_players(session: &Session) -> Result<Vec<SquadPlayer>, String>
```

流程：

```text
human_clubs(session)
  → 每个主控俱乐部
  → club_teams
  → teams.first()      第一支球队
  → team_players
```

### 为什么取第一支球队

上游对俱乐部 `teams` 列表的说明是“从高级队开始”。工具要的是“控制的队伍”，所以取
`teams.first()`。

预备队、青年队和关联 B 队不在这个函数里。它们也在俱乐部下面，但属于另外的球队列表项；
如果以后要把它们一起列出，改这里遍历全部 `teams`，再按 UID 去重即可。

### 偏移缓存跨球队共享

```rust
let mut shifts: HashMap<u64, u64> = HashMap::new();
```

同一支球队里大部分球员属于同一个类，而人员区块偏移是对象类的属性。缓存按 vtable 复用，
`players::read_player` 每个类只调用一次 `person_shift`。多个主控俱乐部共用同一份缓存也
没有问题，因为键是进程内唯一的 vtable 地址。

### 空结果

```rust
if roster.is_empty() {
    return Err("the human manager's first team has no readable players".to_owned());
}
```

俱乐部没有球队时只警告并跳过；所有俱乐部都没有读到球员才返回错误。这样“某个俱乐部数据
异常”和“完全没有可读名单”能区分开。

## `club_teams`

```rust
fn club_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String>
```

读俱乐部对象自己的球队列表，并做四项校验：

```rust
if !is_user_pointer(club.address) { ... }
if read_u32(club.address + c.uid) != club.uid { ... }
```

- 地址必须是用户态指针；
- 地址处的 UID 必须仍是 `human.rs` 读到的 UID。游戏重载或地址失效后，这里会立刻发现，
  而不是把别的对象当成俱乐部。

```rust
if list.len() > MOST_TEAMS { ... }
```

一个俱乐部通常只有几支球队。超过 `16` 说明列表头可能读错，按错误处理。

```rust
for &team in &teams {
    if !is_user_pointer(team) { ... }
    if read_u64(team + t.club) != club.address { ... }
}
```

每个球队都必须指回这个俱乐部。这一条比“数量看起来对”更强：即使列表里混入别的指针，
也能在读名单之前停下来。

## `team_players`

```rust
fn team_players(
    session: &Session,
    team: u64,
    today: Option<FmDate>,
    shifts: &mut HashMap<u64, u64>,
    warn: &mut dyn FnMut(String),
) -> Result<Vec<SquadPlayer>, String>
```

1. 用 `PointerList` 读 `team + team.players` 的指针列表；
2. 每个对象交给 `players::read_player`；
3. 读不出的对象跳过，原因通过 `warn` 输出；
4. 组装 `SquadPlayer`。

### 姓名

```rust
let name = match (player.first_name, player.last_name) {
    (Some(first), Some(last)) => format!("{first} {last}"),
    (Some(first), None) => first,
    (None, Some(last)) => last,
    (None, None) => format!("UID {}", player.uid),
};
```

姓名片段由游戏单独保存，可能只有一部分。两种情况都保留能读到的部分；全都没有时仍然
给一个可区分的标识，避免输出空行。

### 年龄

```rust
let age = player
    .date_of_birth
    .zip(today)
    .and_then(|(birth, today)| birth.age_on(today));
```

`FmDate::age_on` 由上游实现，按“生日是否已过”计算整岁，不是简单减年份。生日或游戏日期
缺失时保持 `None`，由工具输出为空。

## 必要性

这一层把三个上游能力拼成工具要的结果：

```text
human_clubs       人类俱乐部
PointerList       俱乐部的球队列表、球队的球员列表
read_player       每个球员的字段
```

它自己不定义偏移，不自己探测人员区块，也不扫描总表。保留这一层的理由是：

- “俱乐部 → 球队 → 球员”的顺序和校验集中在一个地方；
- 输出字段的整理（姓名、年龄）只有一份；
- 以后加“所有球队”“关联 B 队”或 JSON 输出时，不需要改底层读取。

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的
公开函数，也可以用它替换 `club_teams` 和 `team_players` 的一部分。
