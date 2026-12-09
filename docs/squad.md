# `squad.rs`

从人类经理执教的俱乐部出发，读出其所有球队的球员。CA 的年龄规则和写回在 [boost.md](boost.md)。

球员字段和公开类型 `Player` 由 [players.md](players.md) 定义，这里只负责把名单里的对象交给 `read_player`。

## `human_team_players`

```rust
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String>
```

流程：

```text
keeper_clubs(session)
  → 每个主控俱乐部
  → club_team_addresses + linked_team_addresses
  → 球队地址去重
  → 每支球队
  → human_team_objects   收集对象并检查重复
  → read_player          逐个读字段
```

### 所有球队

工具要的是人类经理控制的所有球队：俱乐部自己的 `teams` 列表（含预备队、青年队），再加上 `linked_team_addresses` 里运营的其他俱乐部高级球队（例如 B 队）。两部分合并后按地址去重，同一支球队不会读两遍。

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

## `club_team_addresses` 与 `linked_team_addresses`

这两个函数在 [human.md](human.md) 里，负责俱乐部的球队列表和关联球队校验；本文件只调用它们并合并结果。

## `human_team_objects`

```rust
pub(crate) fn human_team_objects(session: &Session) -> Result<Vec<u64>, String>
```

1. 遍历每个主控俱乐部；
2. 合并 `club_team_addresses` 和 `linked_team_addresses`，按球队地址排序去重；
3. 对每支球队直接读 `team + team.players` 的指针列表；`Ok(None)` 同样按“列表不合法”报错；
4. 按对象地址检查重复，第二次出现即报错；`players::is_virtual_player` 识别出的灰人没有真实能力字段，跳过；
5. 返回全部对象，由 `human_team_players` 用 `read_player` 读取字段并组装 `Player`。

`boost.rs` 也通过它拿到要写回的球员对象。

## 必要性

这一层把三个上游能力拼成工具要的结果：

```text
keeper_clubs           训练经理直接记录的俱乐部
club_team_addresses    俱乐部自己的球队列表
linked_team_addresses  关联球队列表
PointerList            球队的球员列表
read_player            每个球员的字段
```

它自己不定义偏移，不自己探测人员区块，也不扫描总表。保留这一层的理由是：

- “俱乐部 → 球队 → 球员”的顺序和重复校验集中在一个地方；
- `boost.rs` 直接复用 `human_team_objects`，不用再走一遍名单；
- 以后加“所有球队”“关联 B 队”或 JSON 输出时，不需要改底层读取。

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的公开函数，也可以用它替换这里的球员列表读取。
