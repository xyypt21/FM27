# 上游私有实现与本仓库的对应

这个仓库有几处功能与上游 `fmlibre-core` 重合，但上游要么标成 `pub(crate)`，要么只提供
需要扫完整实体表的公开入口。这些重写集中放在 `src/upstream/`，这份文档是它们的总说明，
升级上游时按这里逐项核对。

```text
src/upstream/
  mod.rs             模块入口，只声明下面两个模块
  mod.md             本文件：对照表、维护检查、去留
  pointer_list.rs    对应上游私有的 PointerList
  pointer_list.md
  players.rs         对应上游私有的 person_shift，以及公开但需全表的读取
  players.md
```

```rust
pub(crate) mod players;
pub(crate) mod pointer_list;
```

只把“与上游私有实现对应”的代码放在这里。`human.rs` 和 `squad.rs` 是本仓库自己的组合
逻辑，留在上一级；它们调用 `upstream`，不反向依赖。

## 基准版本

记录基于 `Cargo.lock` 锁定的上游 `main`：

```text
35a2c4c469e745fb2683032b7433fffc8e3e1d83
```

行号会随上游提交变化，下面的位置只用于快速定位，不应当成长期契约。升级后重新运行
“维护检查”里的命令即可。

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

| 上游项 | 可见性 | 本仓库对应 | 关系 |
| --- | --- | --- | --- |
| `PointerList` | `pub(crate)` | `src/upstream/pointer_list.rs` | 同名只读重写；错误改成 `String`；不带写回字段 |
| `person_shift` / `name_score` | `pub(crate)` | `src/upstream/players.rs` 的 `PlayerType::shift` | 用“类名 → 类型 → layout 偏移”代替打分探测 |
| `read_players` | 公开，但扫完整球员表 | `src/upstream/players.rs` 的 `read_player` | 只读一名球员，不复刻完整 `PlayerSummary` |
| `read_player_details` | 公开，但需要 `&PlayerSummary` | `src/squad.rs` 的 `SquadPlayer` | 不建 `PlayerSummary`，直接从球队名单对象读 |
| `Session::club_teams` | 公开，但需要 `PlayerIndex` | `src/squad.rs` 的 `club_teams` | 同样避开完整球员表 |

注意：当前上游没有名为 `read_player` 的私有函数。本仓库的 `read_player` 是我们自己起的
名字，用来表示“只读一个球员对象”，不是上游同名的复制。

## 逐项说明

### `PointerList`

上游 `crates/fmlibre-core/src/transfer.rs` 里：

```rust
pub(crate) struct PointerList
pub(crate) fn read / read_or_empty / read_up_to / len / elements
```

它同时服务于读取和写回（移动、解约等），因此带有 header、`Patches` 等工具不需要的
东西。上游 `lib.rs` 的 `pub use transfer::{...}` 也没有导出它。

这里只保留：

```text
(begin, end, capacity) → 校验 → elements
```

- 错误类型改成 `String`，和工具其他读取保持一致；
- `capacity` 只用于校验，不保存；
- 不提供任何写入方法。

`Session::club_teams` 虽然是公开的，但它需要 `PlayerIndex`，而 `PlayerIndex` 来自完整
球员表。用它就回到“扫描总表再过滤”，违反定向读取的目标。

### `person_shift` / `name_score` → `PlayerType::shift`

上游 `crates/fmlibre-core/src/players.rs` 里：

```rust
pub(crate) fn person_shift(process: &Process, p: &PlayerLayout, object: u64) -> u64
pub(crate) fn name_score(...) -> u32
```

`person_shift` 在候选偏移里挑“姓名解码得分最高”的一个。这里用对象类名决定球员类型，
再按类型取 layout 中的偏移：

```rust
Self::Player => Some(0),
Self::PlayerCoach => layout.person_block_shifts.iter().copied().find(|&shift| shift != 0),
```

数值来自 `person_block_shifts`，没有写死。未知类返回 `None`，由调用方跳过，而不是让打分
逻辑猜。

### `read_players` / `read_player_details`

上游公开了这两个入口：

- `read_players` 从玩家实体数组读完整列表；
- `read_player_details` 需要先有一个 `PlayerSummary`，再补全字段。

它们都要求先在完整球员表上建立索引。工具只需要人类俱乐部一支球队的名单，所以走：

```text
球队对象 → 球队名单指针列表 → 单个球员对象
```

`read_player` 只读 UID、姓名片段、生日、CA、PA；遇到未知类直接跳过；类型解析结果按
vtable 缓存；异常通过 `warn` 交给调用方。

## 维护检查

升级上游后，按顺序做：

```powershell
# 1. 看 Cargo.lock 现在锁定的 commit
Select-String -Path Cargo.lock -Pattern 'name = "fmlibre-core"' -Context 0,4

# 2. 让 cargo 拉取并显示实际使用的 rev
cargo tree -p fm27-human-club | Select-String 'fmlibre-core'

# 3. 在 cargo 的 checkout 里核对可见性
rg -n "pub\(crate\) (struct PointerList|fn person_shift|fn name_score)" <checkout>\crates\fmlibre-core\src
rg -n "pub fn (read_players|read_player_details)" <checkout>\crates\fmlibre-core\src
rg -n "pub use (transfer|players)" <checkout>\crates\fmlibre-core\src\lib.rs
```

`<checkout>` 一般是：

```text
%USERPROFILE%\.cargo\git\checkouts\fmlibreeditor-*\ <rev>\
```

如果设置了 `CARGO_HOME`，从实际值出发，例如本机是
`D:\scoop\persist\rustup\.cargo\git\checkouts\...`。

### 检查结果怎么处理

| 上游变化 | 处理 |
| --- | --- |
| `PointerList` 出现在 `pub use transfer` | 删除 `src/upstream/pointer_list.rs`，改调上游 |
| 出现不需要 `PlayerSummary` 的公开单球员读取 | 删除 `src/upstream/players.rs` 的字段读取，保留类型映射 |
| 出现公开的“类名 → 类型/偏移”函数 | 删除 `PlayerType` 和 `player_type_of` |
| 出现公开的 human club 定向读取 | 删除 `src/human.rs` 的指针链 |

每一处删除都不会影响 `tools/`，因为它们只依赖 `Club` 和 `SquadPlayer`。

### 只看编译依赖时的提醒

```powershell
Get-Content target\debug\fm27-human-club.d
```

会列出 `src/` 下所有文件，因为 `lib.rs` 用 `mod` 把它们都编进了库。它回答“编译了哪些
文件”，不回答“执行到哪些函数”。判断后者要从 `use` 和调用链看，见各文件的 `.md`。

## 如果改为复制上游代码

当前实现是按公开 layout 重写的，不是复制上游私有代码。如果以后选择直接复制，需要：

- 保留 GPL-3.0-or-later 许可与上游署名；
- 记录复制自哪个 commit；
- 在升级上游时对比这些文件的差异。

这也是把差异集中记录在这里的原因：改动边界清楚，升级时不必翻遍整个仓库。
