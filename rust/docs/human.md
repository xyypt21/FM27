# `human.rs`

人类经理控制的所有球队和球员。入口是 `managed_teams` 和 `human_team_players`：前者从主控俱乐部出发，合并俱乐部自己的球队和关联球队；后者再遍历这些球队读球员。

俱乐部和球队由 [clubs.md](clubs.md) 读取，球员字段由 [players.md](players.md) 读取。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `managed_teams` | `Vec<Team>` | 人类经理控制的所有球队 |
| `human_team_players` | `Vec<Player>` | 这些球队里的所有球员 |
| `duplicate` | `Result<(), String>` | 空列表或重复值报错 |

## `managed_teams`

```rust
pub(crate) fn managed_teams(session: &Session) -> Result<Vec<Team>, String>
```

先用 [clubs.md](clubs.md) 的 `keeper_club` 找到主控俱乐部，再合并两类球队：

- 主控俱乐部 `layout.club.teams` 列表里的球队，例如第一队、青年队；
- 主控俱乐部 `layout.club.linked_teams` 列表里的关联球队，例如 B 队。

关联球队本身就是 `db::TEAM`，直接进入结果，不再转换成所属俱乐部，也不再去对方的球队列表里展开。合并后先对球队地址检测重复；同一支球队出现两次时报错，不静默去重。

流程：

```text
clubs::keeper_club
  → 主控俱乐部地址
  → team_addresses(layout.club.teams)
  → linked_teams(layout.club.linked_teams)
  → duplicate 检查球队地址
  → 每个地址包装成 Team { address }
  → Vec<Team>
```

## `human_team_players`

```rust
pub(crate) fn human_team_players(session: &Session) -> Result<Vec<Player>, String>
```

遍历 `managed_teams` 返回的每支球队：

```text
managed_teams(session)
  → 每支球队
  → PointerList          球队的球员列表
  → read_player          逐个读字段（灰人返回 None，跳过）
  → duplicate            按球员 UID 检查重复
```

同一名球员只应出现在一份名单里。读完所有球队后，把 UID 转成 `Vec<u64>` 调用 `duplicate`，第二次出现就报错，不静默去重。同一对象重复出现时 UID 也相同，所以不需要再单独检查对象地址。

灰人在 `read_player` 里返回 `None`，不会进入 `roster`，也不参与 UID 检查。

所有球队都没有读到真实球员时，`roster` 为空；`duplicate` 对空列表返回 `the list is empty`。这里不再区分是球队没有对象，还是对象全是灰人。

## `duplicate`

```rust
pub(crate) fn duplicate(values: &[u64]) -> Result<(), String>
```

只接收 `u64`：空列表返回 `the list is empty`，出现第二次的值返回 `0x... appears more than once`。俱乐部地址、球队地址和球员 UID 都可以先转成 `u64` 再传入。

函数对每个值检查前面是否已经出现过，调用方先把条目收集完，最后调用一次。球队地址和球员 UID 都走它，不静默去重。

## 必要性

这一层把“控制哪些俱乐部和球队”与“球队里有哪些球员”连起来：

```text
clubs::keeper_club   主控俱乐部
clubs                球队列表、关联球队
players              每个球员的字段
```

球队范围的判断集中在 `human.rs`，`clubs.rs` 只提供底层读取，`players.rs` 只处理单个球员。增长规则在 Python 里，见 [../../python/docs/boost.md](../../python/docs/boost.md)；写回由 [ability.md](ability.md#write_player_ability) 的 `write_player_ability` 完成。

桥的 `players` 直接复用 `human_team_players`，Python 写回时用 `Player::address`，不用再走一遍名单。
