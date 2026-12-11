# `human.rs`

人类经理控制的俱乐部、球队和球员。从训练经理的 keeper 列表找到主控俱乐部，再合并俱乐部自己的球队和关联球队，最后遍历球队名单读球员。

球员字段由 [players.rs](crate::players) 读取；本文件只负责俱乐部和球队的定位、名单展开和重复检测。

| 函数 | 返回 | 作用 |
| --- | --- | --- |
| `keeper_club` | `Club` | 训练经理 keeper 列表里的主控俱乐部 |
| `linked_teams` | `Vec<u64>` | 俱乐部的关联球队地址 |
| `team_addresses` | `Vec<u64>` | 俱乐部某个偏移处的球队地址列表 |
| `managed_teams` | `Vec<Team>` | 人类经理控制的所有球队 |
| `human_team_players` | `Vec<Player>` | 这些球队里的所有球员 |
| `duplicate` | `Result<(), String>` | 空列表或重复值报错 |

## `Club` 与 `Team`

俱乐部对应 `db::CLUB`，球队对应 `db::TEAM`。两者都只保存对象地址：

```rust,ignore
pub(crate) struct Club {
    pub(crate) address: u64,
}

pub(crate) struct Team {
    pub(crate) address: u64,
}
```

地址只在当前游戏进程内有效。类名和 layout 一样绑定当前 build，版本变化时要一起核对。

## `keeper_club`

```rust,ignore
pub(crate) fn keeper_club(session: &Session) -> Result<Club, String>
```

`FamiliarityLayout` 是上游为“训练经理”维护的 layout，里面有 `managers`（keeper 列表位置）和 `club`（keeper 对象里的俱乐部指针位置）。`manager_place(Manager::Training)` 给出训练经理静态指针的 RVA。

读取顺序：

```text
manager  = read_u64(plugin.base + place.rva)
begin    = read_u64(manager + familiarity.managers)
keeper   = read_u64(begin)
address  = read_u64(keeper + familiarity.club)
```

keeper 列表是 `(begin, end)` 两个地址，每 8 字节一项。正常存档只有一个 human manager，所以只读 `begin` 处的第一个 keeper，不遍历列表。读取失败直接返回错误，不跳过，避免调用方拿到不完整的结果。

最后用 `class_of` 确认 `address` 是 `db::CLUB`；类名读不出或不对都返回错误。

## `linked_teams` 与 `team_addresses`

```rust,ignore
pub(crate) fn linked_teams(session: &Session, club: u64) -> Result<Vec<u64>, String>
pub(crate) fn team_addresses(session: &Session, club: u64, offset: u64) -> Result<Vec<u64>, String>
```

`team_addresses` 读 `club` 在 `offset` 处的球队指针列表，逐项做 `db::TEAM` 类名校验，返回球队对象地址。`layout.club.teams` 和 `layout.club.linked_teams` 都走这个函数，区别只在传入的偏移。

列表头全零时按空列表处理；列表本身不是合法指针列表时返回错误，不静默当作空列表。类名读不出或不对都返回错误。

`linked_teams` 只是 `team_addresses` 的包装：`layout.club.linked_teams` 没有放置时直接返回空列表。关联球队本身就是 `db::TEAM`，这里不读取它所属的俱乐部。

## `managed_teams`

```rust,ignore
pub(crate) fn managed_teams(session: &Session) -> Result<Vec<Team>, String>
```

先用 `keeper_club` 找到主控俱乐部，再合并两类球队：

- 主控俱乐部 `layout.club.teams` 列表里的球队，例如第一队、青年队；
- 主控俱乐部 `layout.club.linked_teams` 列表里的关联球队，例如 B 队。

关联球队直接进入结果，不再转换成所属俱乐部，也不再去对方的球队列表里展开。合并后对球队地址检测重复；同一支球队出现两次时报错，不静默去重。

```text
keeper_club
  → 主控俱乐部地址
  → team_addresses(layout.club.teams)
  → linked_teams(layout.club.linked_teams)
  → duplicate 检查球队地址
  → 每个地址包装成 Team { address }
```

## `human_team_players`

```rust,ignore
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

同一名球员只应出现在一份名单里。读完所有球队后，把 UID 转成 `Vec<u64>` 调用 `duplicate`，第二次出现就报错。同一对象重复出现时 UID 也相同，所以不需要再单独检查对象地址。

灰人在 `read_player` 里返回 `None`，不会进入 `roster`，也不参与 UID 检查。所有球队都没有读到真实球员时，`roster` 为空，`duplicate` 对空列表返回 `the list is empty`。

## `duplicate`

```rust,ignore
pub(crate) fn duplicate(values: &[u64]) -> Result<(), String>
```

只接收 `u64`：空列表返回 `the list is empty`，出现第二次的值返回 `0x... appears more than once`。俱乐部地址、球队地址和球员 UID 都可以先转成 `u64` 再传入。

函数对每个值检查前面是否已经出现过，调用方先把条目收集完，最后调用一次。球队地址和球员 UID 都走它，不静默去重。

## 与相邻模块的分工

```text
ability.rs   内存读写、校验和年龄计算
players.rs   单个球员的读取和写入
human.rs     主控俱乐部 → 球队列表 → 关联球队 → 球员名单
bridge.rs    连接、协议和 JSON 主循环
```

球队范围的判断集中在 `human.rs`，`players.rs` 只处理单个球员。增长规则在 Python 里，见 `python/docs/boost.md`；写回由 [write_player_ability](crate::players::write_player_ability) 完成。

桥的 `players` 直接复用 `human_team_players`，Python 写回时用 `Player::address`，不用再走一遍名单。
