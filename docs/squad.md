# `squad.rs`

从人类经理控制的球队出发，读出这些球队的球员。增长规则在 Python 里，见 [../python/docs/boost.md](../python/docs/boost.md)；写回由 [players.md](players.md) 的 `write_player_ability` 完成。

球队范围由 [teams.md](teams.md) 的 `managed_teams` 提供；这里只负责“球队 → 球队名单 → 球员”。球员字段和公开类型 `Player` 由 [players.md](players.md) 定义。

## `human_team_players`

```rust
pub fn human_team_players(session: &Session) -> Result<Vec<Player>, String>
```

流程：

```text
managed_teams(session)
  → 每支球队
  → PointerList          球队的球员列表
  → read_player          逐个读字段（灰人返回 None，跳过）
  → duplicate            按球员 UID 检查重复
```

### 所有球队

直接遍历 `managed_teams`，不再关心俱乐部层级。俱乐部已经由 `human.rs` 选出，`teams.rs` 把它们展开成第一队、青年队和关联球队。

### 不重复

```rust
let uids: Vec<u64> = roster.iter().map(|player| u64::from(player.uid)).collect();
duplicate(&uids)?;
```

同一名球员只应出现在一份名单里。读完所有球队后，把 UID 收集成 `Vec<u64>` 调用 `lib::duplicate`，第二次出现就报错，不静默去重。同一对象重复出现时 UID 也相同，所以不需要再单独检查对象地址。

灰人在 `read_player` 里返回 `None`，不会进入 `roster`，也不参与 UID 检查。

### 人员区块偏移

球员对象先按 RTTI 类名确认类型，再按类选择 layout 的人员区块偏移：`db::ACTUAL_PLAYER` 用 0，`db::ACTUAL_PLAYER_AND_NON_PLAYER` 用 `0xF8`，其他类报错。具体见 [players.md](players.md)。

### 空结果

所有球队都没有读到真实球员时，`roster` 为空；`duplicate` 对空 UID 列表返回 `the address list is empty`。这里不再区分是球队没有对象，还是对象全是灰人。

## 必要性

这一层把“控制哪些球队”和“球队里有哪些球员”分开：

```text
managed_teams   人类经理控制的球队
PointerList     球队的球员列表
read_player     每个球员的字段
```

它自己不定义偏移，不自己探测人员区块，也不扫描总表。保留这一层的理由是：

- 球队范围的判断集中在 `human.rs`，这里只做名单遍历；
- 重复校验集中在这里；
- 桥的 `players` 直接复用 `human_team_players`，Python 写回时用 `Player::address`，不用再走一遍名单。

如果工具以后只需要更少的字段，可以把这个文件缩小；如果上游提供了“直接读某队名单”的公开函数，也可以用它替换这里的球员列表读取。
