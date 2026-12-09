# `squad.rs`

从人类经理执教的俱乐部出发，读出其所有球队的球员。CA 的年龄规则和写回在 [boost.md](boost.md)。

球员字段和公开类型 `Player` 由 [players.md](players.md) 定义，这里只负责把名单里的对象交给 `read_player`。

## `human_team_players`

```rust
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String>
```

流程：

```text
human_clubs(session)
  → 每个主控俱乐部
  → club_teams + linked_teams
  → 球队地址去重
  → 每支球队
  → human_team_objects   收集对象并检查重复
  → read_player          逐个读字段
```

### 所有球队

工具要的是人类经理控制的所有球队：俱乐部自己的 `teams` 列表（含预备队、青年队），再加上 `linked_teams` 里运营的其他俱乐部高级球队（例如 B 队）。两部分合并后按地址去重，同一支球队不会读两遍。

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

## `linked_teams`

```rust
fn linked_teams(session: &Session, club: &Club) -> Result<Vec<u64>, String>
```

读俱乐部对象里的关联球队列表，返回其他俱乐部运营、但由该俱乐部控制的高级球队地址，例如 B 队。`layout.club.linked_teams` 没有放置时直接返回空列表；列表头是三个零时也按空列表处理。

这个列表只是指针，可能包含当前俱乐部自己的球队、失效对象或重复项，所以每条都要校验：

```text
team 是用户指针
  → team + team.club 是另一个用户指针，且不等于当前俱乐部
  → 所属俱乐部的 UID 非 0
  → team 出现在所属俱乐部自己的球队列表里
```

四项都成立才保留；按“所属俱乐部地址 + 球队在列表中的下标”去重。这样能避免把碰巧可读的指针当成关联球队，进而把无关球员算进名单。

## `human_team_objects`

```rust
pub(crate) fn human_team_objects(session: &Session) -> Result<Vec<u64>, String>
```

1. 遍历每个主控俱乐部；
2. 合并 `club_teams` 和 `linked_teams`，按球队地址排序去重；
3. 对每支球队直接读 `team + team.players` 的指针列表；`Ok(None)` 同样按“列表不合法”报错；
4. 按对象地址检查重复，第二次出现即报错；`db::VIRTUAL_PLAYER`（灰人）没有真实能力字段，跳过；
5. 返回全部对象，由 `human_team_players` 用 `read_player` 读取字段并组装 `Player`。

`boost.rs` 也通过它拿到要写回的球员对象。

## 必要性

这一层把三个上游能力拼成工具要的结果：

```text
human_clubs       人类俱乐部
PointerList       俱乐部的球队列表、关联球队列表、球队的球员列表
read_player       每个球员的字段
```

它自己不定义偏移，不自己探测人员区块，也不扫描总表。保留这一层的理由是：

- “俱乐部 → 球队 → 球员”的顺序和重复校验集中在一个地方；
- `boost.rs` 直接复用 `human_team_objects`，不用再走一遍名单；
- 以后加“所有球队”“关联 B 队”或 JSON 输出时，不需要改底层读取。

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的公开函数，也可以用它替换 `club_teams` 的一部分。
