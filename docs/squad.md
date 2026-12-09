# `squad.rs`

从人类经理控制的球队出发，读出这些球队的球员。CA 的年龄规则和写回在 [boost.md](boost.md)。

球队范围由 [teams.md](teams.md) 的 `managed_teams` 提供；这里只负责“球队 → 球队名单 → 球员”。球员字段和公开类型 `Player` 由 [players.md](players.md) 定义。

## `human_team_players`

```rust
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String>
```

流程：

```text
managed_teams(session)
  → 每支球队
  → human_team_objects   收集对象并按对象地址检查重复
  → read_player          逐个读字段（灰人返回 None，跳过）
  → 按球员 UID 再检查一次重复
```

### 所有球队

直接遍历 `managed_teams`，不再关心俱乐部层级。俱乐部已经由 `human.rs` 选出，`teams.rs` 把它们展开成第一队、青年队和关联球队。

### 不重复

```rust
let uids: Vec<u64> = roster.iter().map(|player| u64::from(player.uid)).collect();
duplicate(&uids)?;
```

`human_team_objects` 先按对象地址检查，防止同一对象出现在多支球队名单里；`human_team_players` 读出字段后再把 UID 收集成 `Vec<u64>`，调用 `lib::duplicate` 检查，防止不同对象带着同一个 UID。两次检查都在把结果交给调用方之前，出现重复就直接报错，不静默去重。

按对象地址检查时发生在读字段之前，所以有重复时不会输出半份名单；按 UID 检查发生在灰人跳过之后，只针对最终会出现在结果里的球员。空名单在前面已经单独报错，因此 `duplicate` 在这里只会报重复。

### 人员区块偏移

球员对象先按 RTTI 类名确认类型，再按类选择 layout 的人员区块偏移：`db::ACTUAL_PLAYER` 用 0，`db::ACTUAL_PLAYER_AND_NON_PLAYER` 用 `0xF8`，其他类报错。具体见 [players.md](players.md)。

### 空结果

```rust
if roster.is_empty() {
    return Err("the human manager's teams have no readable players".to_owned());
}
```

所有球队都没有读到球员才返回错误。这表示整份名单为空，而不是某支球队的数据异常。

## `human_team_objects`

```rust
pub(crate) fn human_team_objects(session: &Session) -> Result<Vec<u64>, String>
```

1. 遍历 `managed_teams` 返回的每支球队；
2. 直接读 `team + team.players` 的指针列表；`Ok(None)` 同样按“列表不合法”报错；
3. 按对象地址检查重复，第二次出现即报错；
4. 返回全部对象；`human_team_players` 用 `read_player` 读取字段，灰人返回 `None` 时跳过。

`boost.rs` 也通过它拿到要写回的球员对象。

## 必要性

这一层把“控制哪些球队”和“球队里有哪些球员”分开：

```text
managed_teams   人类经理控制的球队
PointerList     球队的球员列表
read_player     每个球员的字段
```

它自己不定义偏移，不自己探测人员区块，也不扫描总表。保留这一层的理由是：

- 球队范围的判断集中在 `human.rs`，这里只做名单遍历；
- 重复校验集中在一个地方；
- `boost.rs` 直接复用 `human_team_objects`，不用再走一遍名单。

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的公开函数，也可以用它替换这里的球员列表读取。
