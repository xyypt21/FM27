# `squad.rs` — 球队名单

## 职责

从球队自己的球员列表读取名单，不经过游戏的球员总表。

## 内部函数

```rust
pub(crate) fn team_players(session: &Session, team: u64) -> Result<Vec<TeamPlayer>, String>;
```

流程：

```text
team + layout.team.players
  → PointerList::read()
  → PointerList::elements()
  → 每个对象交给 player::read_player()
  → 过滤掉读不出的对象
```

## 偏移缓存

`read_player` 需要按对象类名探测人员区块偏移。这里用一个 `HashMap<u64, u64>` 缓存：

```rust
let mut shifts: HashMap<u64, u64> = HashMap::new();
```

同一类名的球员只探测一次。

## 空列表

球队没有球员列表时返回空 `Vec`，不是错误。

## 相关文件

- `player.md`：单个球员的读取细节
- `pointer.md`：指针列表
- `club.md`：球队地址来自俱乐部
