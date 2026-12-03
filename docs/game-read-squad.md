# 定向读取：球队名单

实现在 `fmlibre-core` 的 `growth` 模块（`growth::team_players`）。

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
  → 每个对象交给 growth::read_player()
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

## 内存示例

球队对象在 `+0x38` 处保存 `players` 列表头（地址为示例）：

```text
球队 0x0000_01F2_1A2B_5000
  +0x38  players begin     0x0000_01F2_1A2B_6100
  +0x40  players end       0x0000_01F2_1A2B_61C8
  +0x48  players capacity  0x0000_01F2_1A2B_61C8
```

长度：

```text
len = (0x61C8 − 0x6100) / 8 = 25
```

指针区：

```text
0x0000_01F2_1A2B_6100  → 0x0000_01F2_1A2B_7000  球员对象
0x0000_01F2_1A2B_6108  → 0x0000_01F2_1A2B_7040  球员对象
0x0000_01F2_1A2B_6110  → 0x0000_01F2_1A2B_7080  球员对象
...
0x0000_01F2_1A2B_61C0  → 0x0000_01F2_1A2B_7F00  第 25 个球员
```

每个对象交给 `read_player()`；UID 为 0、指针无效或字段读不出的对象会被跳过。

如果 `begin == end`，例如：

```text
  +0x38  players begin     0x0000_01F2_1A2B_6100
  +0x40  players end       0x0000_01F2_1A2B_6100
```

则名单为空，返回 `Ok(vec![])`。

## 相关文件

- `game-read-player.md`：单个球员的读取细节
- [pointer-lists.md](pointer-lists.md)：指针列表
- `game-read-club.md`：球队地址来自俱乐部
