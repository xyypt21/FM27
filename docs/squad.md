# `squad.rs`

从人类经理执教的俱乐部出发，读出其所有球队的球员，整理成可以直接显示的行；也提供把这些球员的 CA 统一加一。

## `SquadPlayer`

```rust
pub struct SquadPlayer {
    pub name: String,
    pub uid: u32,
    pub date_of_birth: FmDate,
    pub current_ability: u16,
    pub potential_ability: i16,
}
```

- `name`：名和姓用空格连接；两者在读球员时都是必读字段。
- `date_of_birth`：出生日期；在读球员时是必读字段。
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
  → human_team_objects   收集对象并检查重复
  → read_player          逐个读字段
```

### 所有球队

上游对俱乐部 `teams` 列表的说明是“从高级队开始”。工具要的是人类经理控制的所有球队，所以遍历全部 `teams`，包括预备队、青年队和关联 B 队。

### 不重复

```rust
if !seen.insert(object) {
    return Err(format!(
        "player object {object:#x} appears in more than one team (again in team {team:#x})"
    ));
}
```

同一名球员只应属于一支球队。遍历时按对象地址记录已经出现的球员，第二次出现就报错，不再输出重复行，也不静默去重。检查发生在读字段之前，所以有重复时不会输出半份名单。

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

### 姓名

```rust
let name = format!("{} {}", player.first_name, player.last_name);
```

姓名在 `players::read_player` 里已经确认能读出，这里只负责拼接。

### 出生日期

```rust
date_of_birth: player.date_of_birth,
```

生日在 `players::read_player` 里已经确认能读出，这里原样传给 `SquadPlayer`，不再计算年龄。日期格式化由工具负责，`FmDate` 本身只保存年、月、日。

## `human_team_objects`

```rust
fn human_team_objects(session: &Session) -> Result<Vec<u64>, String>
```

1. 遍历每个主控俱乐部的每支球队；
2. 用 `team_objects` 读 `team + team.players` 的指针列表；`Ok(None)` 同样按“列表不合法”报错；
3. 按对象地址检查重复，第二次出现即报错；
4. 返回全部对象，由 `human_team_players` 用 `read_player` 读取字段并组装 `SquadPlayer`。

## `boost_human_team_abilities`

```rust
pub fn boost_human_team_abilities(session: &Session, delta: i16) -> Result<usize, String>
```

遍历路径和 `human_team_players` 相同，但每个对象多一步写回：

```rust
if !session.process.can_write() {
    return Err("the game was opened read-only".to_owned());
}
let player = read_player(session, object)?;
let ability = i32::from(player.current_ability) + i32::from(delta);
let ability = u16::try_from(ability)?;
write_current_ability(session, object, ability)?;
```

- 会话必须以读写方式打开，否则直接报错；
- 重复检测在 `human_team_objects` 里完成，遇到同一名球员出现在多支球队名单时直接报错；
- 读球员、范围检查和写回任何一步失败都会终止，不会跳过；
- 返回实际改动的球员数，一个都没有时返回错误。

`fm27-team-ca` 调用它时 `delta` 是 `1`。

## `team_objects`

```rust
fn team_objects(session: &Session, team: u64) -> Result<Vec<u64>, String>
```

`human_team_objects` 用这个函数读每支球队名单的指针列表，`human_team_players` 和 `boost_human_team_abilities` 都不再各写一遍 `PointerList` 读取和错误处理。

## 必要性

这一层把三个上游能力拼成工具要的结果：

```text
human_clubs       人类俱乐部
PointerList       俱乐部的球队列表、球队的球员列表
read_player       每个球员的字段
```

它自己不定义偏移，不自己探测人员区块，也不扫描总表。保留这一层的理由是：

- “俱乐部 → 球队 → 球员”的顺序和校验集中在一个地方；
- 输出字段的整理（姓名、出生日期）和 CA 写回只有一份；
- 以后加“所有球队”“关联 B 队”或 JSON 输出时，不需要改底层读取。

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的公开函数，也可以用它替换 `club_teams` 和 `team_objects` 的一部分。
