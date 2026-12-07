# 上游的 `pub(crate)` 同名实现

这个仓库有几处和上游 `fmlibre-core` 同名、但上游标成 `pub(crate)` 的实现。它们不能直接
调用，只能在这里重写。这份文档把它们集中记录在一起，方便对照上游变化。

## 为什么不能直接调用

`pub(crate)` 是编译期可见性：只有 `fmlibre-core` 自己内部的模块能调用。下游 crate 无论
用什么配置、宏或 `unsafe` 都绕不过去。可选的只有三种：

```text
1. 重写需要的那部分（当前做法）
2. 让上游把它公开（提 PR 或维护 fork）
3. vendor / patch 上游源码（仓库变大，升级要手动合并）
```

这个项目选 1，因为需要的部分很小，而且其中一些逻辑本来就不想沿用上游的探测方式。

## 对照表

| 上游项 | 上游位置 | 可见性 | 本仓库对应 | 关系 |
| --- | --- | --- | --- | --- |
| `PointerList` | `crates/fmlibre-core/src/transfer.rs` | `pub(crate)` | `src/pointer_list.rs` | 只读重写；错误改成 `String`；不带写回字段 |
| `read_player` | `crates/fmlibre-core/src/players.rs` | `pub(crate)` | `src/players.rs` 的 `read_player` | 只读工具需要的字段，不复刻完整 `PlayerSummary` |
| `person_shift` | `crates/fmlibre-core/src/players.rs` | `pub(crate)` | `src/players.rs` 的 `PlayerType::shift` | 用“类名 → 类型 → layout 偏移”代替打分探测 |
| `PlayerSummary` / `read_players` | `crates/fmlibre-core/src/players.rs` | 公开 | `src/squad.rs` 的 `SquadPlayer` | 上游公开，但要先扫完整球员表；这里走球队名单定向读取 |

## 逐项说明

### `PointerList`

上游实现同时服务于读取和写回（移动、解约等），因此带有 header、`Patches` 等工具不需要
的东西。

这里只保留：

```text
(begin, end, capacity) → 校验 → elements
```

- 错误类型改成 `String`，和工具其他读取保持一致；
- `capacity` 只用于校验，不保存；
- 不提供任何写入方法。

`Session::club_teams` 虽然是公开的，但它需要 `PlayerIndex`，而 `PlayerIndex` 来自完整
球员表。用它就回到“扫描总表再过滤”，违反定向读取的目标。

### `read_player`

上游的 `read_player` 返回完整摘要，并可能用打分选择人员区块偏移。这里需要的是确定性
路径：

```text
vtable → RTTI 类名 → PlayerType → person_block_shifts
```

因此本仓库的 `read_player`：

- 只读 UID、姓名片段、生日、CA、PA；
- 遇到未知类直接跳过，不猜；
- 类型解析结果按 vtable 缓存；
- 通过 `warn` 把异常交给调用方。

它不是上游函数的逐行复制，而是“用上游公开的 layout 和 RTTI 做同一件事的一个子集”。

### `person_shift` → `PlayerType::shift`

上游用分数在候选偏移里挑一个。这里用对象类名决定球员类型，再按类型取 layout 中的偏移：

```rust
Self::Player => Some(0),
Self::PlayerCoach => layout.person_block_shifts.iter().copied().find(|&shift| shift != 0),
```

数值来自 `person_block_shifts`，没有写死。这样新增球员类时可以明确返回 `None` 或补一个
类型，而不是让打分逻辑猜。

## 上游公开之后怎么办

按影响范围从大到小：

```text
公开只读的列表函数
  → 删除 src/pointer_list.rs，调用上游

公开确定性的 read_player / 类型映射
  → 删除 src/players.rs 里的类型与字段读取，保留 SquadPlayer 的整理

公开 human club 的定向读取
  → 删除 src/human.rs 的指针链
```

每一处删除都不会影响 `tools/`，因为它们只依赖 `Club` 和 `SquadPlayer`。

## 如果改为复制上游代码

当前实现是按公开 layout 重写的，不是复制上游私有代码。如果以后选择直接复制，需要：

- 保留 GPL-3.0-or-later 许可与上游署名；
- 记录复制自哪个 commit；
- 在升级上游时对比这些文件的差异。

这也是把差异集中记录在这里的原因：改动边界清楚，升级时不必翻遍整个仓库。
