# 定向读取：球队、名单与关联球队（`squad.rs`）

文件：`crates/fm27-game-read/src/squad.rs`

## 这个文件写什么

`squad.rs` 处理三类读取：

1. 一个俱乐部自己的球队；
2. 一支球队的球员名单；
3. 一个俱乐部运营的其他俱乐部的高级球队（例如 B 队）。

它从游戏自己的球队列表和球员列表出发，不经过俱乐部总表或球员总表。

```rust
pub(crate) fn team_objects_at(session: &Session, club: u64, uid: u32)
    -> Result<Vec<u64>, MoveError>;

pub(crate) fn team_players(session: &Session, team: u64)
    -> Result<Vec<TeamPlayer>, MoveError>;

pub(crate) fn linked_team_addresses(session: &Session, club: u64) -> Vec<u64>;
```

## `team_objects_at`：俱乐部的球队

```text
club
  → 检查用户指针
  → 读 club + layout.club.uid，必须等于传入的 uid
  → 读 club + layout.club.teams 的指针列表
  → 检查列表长度不超过 MOST_TEAMS
  → 对每支球队：
      检查用户指针
      读 team + layout.team.club，必须指回 club
```

### 为什么要同时校验 UID 和反向指针

调用方拿到的俱乐部地址可能已经过期，例如读档后对象被重新分配；也可能只是一个
看起来像俱乐部的地址。校验 UID 可以确认“这个地址还是同一家俱乐部”；校验每支
球队的 `club` 字段指回该地址，可以确认“这个列表确实属于它”。

两层校验都通过后，返回的球队地址才可以安全地交给 `team_players`。

### 什么时候返回空，什么时候返回错误

- `teams` 列表头不合法（不是 `(begin, end, capacity)`）：当作没有列表，返回空 `Vec`；
- 列表合法但长度为 0：返回空 `Vec`；
- UID 不匹配、列表超过 `MOST_TEAMS`、或任意一支球队没有指回俱乐部：返回
  `MoveError::NotAClub { uid }`。

空列表是正常状态；UID 或反向指针不匹配说明调用方给错了俱乐部，应该让错误显式
冒出来，而不是返回空列表掩盖问题。

```rust
const MOST_TEAMS: u64 = 16;
```

俱乐部通常只有几支球队。超过 16 说明读到的列表不是编辑器理解的结构，继续读没有
意义。

## `team_players`：球队名单

```text
team
  → 读 team + layout.team.players 的指针列表
  → 列表不存在：返回空
  → 读出所有球员对象指针
  → 每个对象交给 read_player()
  → 读不出的对象跳过
```

```rust
let mut shifts: HashMap<u64, u64> = HashMap::new();
Ok(objects
    .into_iter()
    .filter_map(|object| read_player(..., object, &mut shifts))
    .collect())
```

### 为什么单个球员失败不报错

名单里可能混有编辑器还不理解的球员子类、临时对象或失效指针。一个对象读失败，
不应该让整份名单都不可用。`filter_map` 跳过 `None`，窗口仍然能显示其余球员。

如果整个列表头都读不出，说明球队地址或 layout 不对，这时由 `PointerList` 返回
错误；`team_players` 不会把这种情况伪装成空名单。

### 为什么复用同一个 `shifts`

同一支球队里大部分球员属于同一个类，人员区块偏移相同。`read_player` 按类名缓存
`shift`，这里传入一个 `HashMap`，让整份名单共享探测结果。这样一支 25 人的球队
通常只需要探测一两次，而不是每个球员都重新打分。

### 为什么不再校验球员是否指回球队

球队地址通常来自 `team_objects_at`，那条路径已经验证了球队属于某个俱乐部。这里
不再额外读取 `player.team` 做反向校验，可以少一次读取；`read_player` 仍然会读出
`team` 字段，供上层判断租借。

## `linked_team_addresses`：关联球队

```rust
pub(crate) fn linked_team_addresses(session: &Session, club: u64) -> Vec<u64>
```

返回该俱乐部运营的其他俱乐部的高级球队地址。上层拿到地址后，再用
`team_players` 读名单。

实际校验在私有的 `linked_team_entries` 里：

```text
club + layout.club.linked_teams
  → PointerList
  → 每个 team
      team 必须是用户指针
      team + layout.team.club 必须是另一个用户指针，且不等于当前 club
      那个俱乐部的 UID 必须非 0
      team 必须出现在那个俱乐部的 team_objects_at 列表里
  → 按 (所属俱乐部, 列表下标) 去重
```

### 为什么要这么多校验

`linked_teams` 只是一个指针列表。列表里的值可能指向：

- 当前俱乐部自己的球队；
- 已经失效的对象；
- 另一个俱乐部，但该俱乐部并不承认这支球队；
- 列表里的空洞或垃圾数据。

只保留“球队指向另一个俱乐部，而且那个俱乐部自己的球队列表也收录了它”的条目，
才能确认这是一条真实的关联关系，而不是一个碰巧可读的指针。

### 为什么按“所属俱乐部 + 下标”去重

同一支关联球队可能在列表里出现多次，或者不同记录解析到同一个俱乐部球队槽。
按 `(owner, index)` 去重比只按球队地址去重更严格：即使地址读法有细微差异，只要
最终落在同一个俱乐部的同一个球队位置，就只保留一次。

### 为什么只返回地址

上层真正需要的是“读哪支球队的名单”。返回完整球队对象或名单会在这里引入缓存，
而刷新间隔只有几十秒，重新读一次更简单。地址是稳定的输入，`team_players` 可以
直接使用。

## 依赖关系

```text
squad.rs
  ├── players.rs       read_player、TeamPlayer
  └── pointer_list.rs  PointerList

clubs.rs
  └── squad.rs         team_objects_at
```

`clubs.rs` 用 `team_objects_at` 判断俱乐部是否真的有球队；`squad.rs` 不反向依赖
`clubs.rs`，避免循环。

## 相关文件

- [clubs.md](clubs.md)：俱乐部身份和人类经理的俱乐部
- [players.md](players.md)：单个球员的读取
- [pointer_list.md](pointer_list.md)：`PointerList` 的头部与合法性检查
