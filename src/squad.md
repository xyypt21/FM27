# `squad.rs`

从人类经理执教的俱乐部出发，读出其所有球队的球员，整理成可以直接显示的行。

## `SquadPlayer`

```rust
pub struct SquadPlayer {
    pub name: String,
    pub uid: u32,
    pub age: u16,
    pub current_ability: u16,
    pub potential_ability: i16,
}
```

- `name`：名和姓用空格连接；两者在读球员时都是必读字段。
- `age`：按游戏当前日期算出的整岁；游戏日期读不出时整次读取报错。生日在读球员时是必读字段。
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
  → 每支球队
  → team_players
```

### 所有球队

上游对俱乐部 `teams` 列表的说明是“从高级队开始”。工具要的是人类经理控制的所有球队，所以遍历全部 `teams`，包括预备队、青年队和关联 B 队。

同一名球员如果同时出现在多支球队的名单里，就会输出多次；不做去重。

### 人员区块偏移

球员对象先按 RTTI 类名确认类型，再按类选择 layout 的人员区块偏移：`db::ACTUAL_PLAYER` 用 0，`db::ACTUAL_PLAYER_AND_NON_PLAYER` 用 `0xF8`，其他类报错。具体见 [players.md](players.md)。

### 空结果

```rust
if roster.is_empty() {
    return Err("the human manager's teams have no readable players".to_owned());
}
```

所有俱乐部、所有球队都没有读到球员才返回错误。这表示整份名单为空，而不是某个俱乐部的数据异常。

## `club_teams`

```rust
fn club_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String>
```

读俱乐部对象自己的球队列表。

```rust
let list = PointerList::read(process, club.address + c.teams)
    .map_err(|error| error.to_string())?
    .ok_or_else(|| format!("club {}: its teams list is not a valid list", club.uid))?;
```

`PointerList::read` 返回 `Result<Option<PointerList>, MoveError>`：`Err` 是内存读不出，`Ok(None)` 是头部内容不构成合法列表。两种都按错误处理，不再把 `None` 当作空球队列表。

然后只保留一项校验：

```rust
for &team in &teams {
    if read_u64(process, team + t.club)? != club.address { ... }
}
```

每个球队都必须指回这个俱乐部。即使列表里混入别的指针，也能在读名单之前停下来。不再回读俱乐部的 UID，也不再限制球队数量。

## `team_players`

```rust
fn team_players(
    session: &Session,
    team: u64,
    today: FmDate,
) -> Result<Vec<SquadPlayer>, String>
```

1. 用 `PointerList` 读 `team + team.players` 的指针列表；`Ok(None)` 同样按“列表不合法”报错；
2. 每个对象交给 `players::read_player`；
3. 类名不对或字段读不出时 `read_player` 返回 `Err`，整次读取终止；
4. 组装 `SquadPlayer`。

### 姓名

```rust
let name = format!("{} {}", player.first_name, player.last_name);
```

姓名在 `players::read_player` 里已经确认能读出，这里只负责拼接。

### 年龄

```rust
let age = player.date_of_birth.age_on(today).ok_or_else(|| {
    format!("player {}: the date of birth is after the game date", player.uid)
})?;
```

`FmDate::age_on` 由上游实现，按“生日是否已过”计算整岁，不是简单减年份；生日晚于游戏日期时返回 `None`，这里当作错误。游戏日期在 `human_team_players` 开头读取，读不出时整次读取直接失败。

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

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的公开函数，也可以用它替换 `club_teams` 和 `team_players` 的一部分。
