# 球队、名单与关联球队（`squad.rs`）

文件：`rust/crates/fm27-game-read/src/squad.rs`

## 为什么需要这个文件

找到俱乐部之后，工具真正需要的是“这支球队有哪些球员”和“这个俱乐部还运营哪些
球队（例如 B 队）”。这两件事都能从游戏自己的对象里直接读，不需要扫描俱乐部总表或
球员总表：

- 俱乐部对象里有球队指针列表；
- 球队对象里有球员指针列表；
- 俱乐部的关联球队列表指向它运营的其他俱乐部的高级球队。

`squad.rs` 把这三条路径集中在一个文件，避免每个调用方自己追随指针。它只读取，
不写内存。

```rust
pub(crate) fn team_objects_at(session, club, uid) -> Result<Vec<u64>, MoveError>;
pub(crate) fn team_players(session, team)      -> Result<Vec<TeamPlayer>, MoveError>;
pub(crate) fn linked_team_addresses(session, club) -> Vec<u64>;
```

## `team_objects_at`：俱乐部的球队

```text
club
  → 检查用户指针
  → 读 club + layout.club.uid，必须等于传入的 uid
  → 读 club + layout.club.teams 的指针列表
  → 列表长度不得超过 MOST_TEAMS
  → 每支球队：
       检查用户指针
       读 team + layout.team.club，必须指回 club
```

### 为什么同时校验 UID 和反向指针

调用方拿到的俱乐部地址可能已经过期：读档后对象会被重新分配，或者传入的只是一个
看起来像俱乐部的地址。UID 相等只能证明“还是同一家俱乐部”，不能证明“这个球队列表
属于它”；每支球队的 `club` 字段指回该地址，才能证明列表没有被错位读取。

两层都通过，返回的球队地址才可以安全交给 `team_players`。少了任何一层，错误都可
能拖到读球员时才爆发，届时的错误信息已经找不到源头。

### 什么时候返回空，什么时候返回错误

- 球队列表头不合法（不是 `(begin, end, capacity)`）：当作没有列表，返回空 `Vec`；
- 列表合法但长度为 0：返回空 `Vec`；
- UID 不匹配、列表超过 `MOST_TEAMS`、或任一球队没有指回俱乐部：返回
  `MoveError::NotAClub { uid }`。

空列表是正常状态，例如俱乐部还没有建队；UID 或反向指针不匹配说明调用方给错了
对象，应该显式失败，而不是用空列表掩盖。

```rust
const MOST_TEAMS: u64 = 16;
```

俱乐部通常只有几支球队。超过 16 说明读到的不是编辑器理解的结构，继续读没有意义。
这个上限也是防御：错误的列表头可能声称有几十万支球队。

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
    .filter_map(|object| read_player(session, object, &mut shifts))
    .collect())
```

### 为什么单个球员失败不报错

名单里可能混有编辑器还不理解的子类、临时对象或失效指针。一个对象读失败就让整份
名单不可用，代价太大。`filter_map` 跳过 `None`，窗口仍然能看到其余球员。

如果整个列表头都读不出，说明球队地址或 layout 不对，这时由 `PointerList` 返回
错误；`team_players` 不会把结构性错误伪装成空名单。

### 为什么共享一个 `shifts`

同一支球队里大部分球员属于同一个类，人员区块偏移 `shift` 相同。`read_player` 按
类名缓存探测结果，这里传入一个 `HashMap` 让整份名单共享。25 人的球队通常只需要
探测一两次，而不是每个球员都重新遍历候选偏移。

### 为什么不再校验球员指回球队

球队地址通常来自 `team_objects_at`，那条路径已经验证过球队属于某个俱乐部。这里
再读一次 `player.team` 做反向校验只会多一次读取；`read_player` 仍然会读出 `team`
字段，供上层判断租借。

## `linked_team_addresses`：关联球队

返回该俱乐部运营的其他俱乐部的高级球队地址，例如一线队对应的 B 队。上层拿到地址
后，再用 `team_players` 读名单。

实际校验在私有的 `linked_team_entries`：

```text
club + layout.club.linked_teams
  → PointerList
  → 每个 team：
       team 必须是用户指针
       team + layout.team.club 必须是另一个用户指针，且不等于当前 club
       那个俱乐部的 UID 必须非 0
       team 必须出现在那个俱乐部的 team_objects_at 列表里
  → 按 (所属俱乐部, 列表下标) 去重
```

### 为什么校验这么多

`linked_teams` 只是一个指针列表，里面的值可能是：

- 当前俱乐部自己的球队；
- 已经失效的对象；
- 另一个俱乐部，但那个俱乐部并不承认这支球队；
- 列表里的空洞或垃圾数据。

只保留“球队指向另一个俱乐部，而且那个俱乐部自己的球队列表也收录了它”的条目，
才能确认这是一条真实的运营关系，而不是一个碰巧可读的指针。关联球队被用来扩大
读取范围，读错会把无关球员算进阵容，所以这里的严格程度比普通列表更高。

### 为什么按“所属俱乐部 + 下标”去重

同一支关联球队可能在列表里重复出现，也可能不同记录解析到同一个俱乐部球队槽。
按 `(owner, index)` 去重比只按地址去重更严格：即使地址读法有细微差异，只要最终
落在同一个俱乐部的同一个位置，就只保留一次。重复计入会让阵容深度虚高。

### 为什么只返回地址

上层真正需要的是“还要读哪支球队的名单”。返回完整对象或缓存名单会在这里引入
生命周期问题，而窗口的刷新间隔足够长，重新读一次更简单。地址是稳定输入，
`team_players` 可以直接使用。

## 依赖关系

```text
squad.rs
  ├── players.rs       read_player、TeamPlayer
  └── pointer_list.rs  PointerList
```

`squad.rs` 不依赖 `clubs.rs`：俱乐部身份由上层先读，再传地址进来。这样没有循环，
也让“找俱乐部”和“读球队”可以分别测试。

## 相关文件

- [clubs.md](clubs.md)：俱乐部身份和人类经理的俱乐部
- [players.md](players.md)：单个球员的读取
- [pointer_list.md](pointer_list.md)：`PointerList` 的头部与合法性检查
