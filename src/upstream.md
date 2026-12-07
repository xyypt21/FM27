# `upstream.rs`

上游 `fmlibre-core` 留在 crate 内部、这里必须重写的实现，集中在这一个文件里。

```text
src/upstream.rs
  PointerList          对应上游 transfer.rs 的 pub(crate) PointerList
  PlayerType / Player  对应上游 players.rs 的私有类型与 person_shift
  read_player          对应上游的定向读取，不复刻完整 PlayerSummary
```

只放“与上游私有实现对应”的代码。`human.rs` 和 `squad.rs` 是本仓库自己的组合逻辑，
留在上一级；它们调用 `upstream`，不反向依赖。

## 为什么不能直接调上游

`pub(crate)` 是编译期可见性：只有 `fmlibre-core` 自己内部的模块能调用。下游 crate 无论
用什么配置、宏或 `unsafe` 都绕不过去。可选的只有三种：

```text
1. 重写需要的那部分（当前做法）
2. 让上游把它公开（提 PR 或维护 fork）
3. vendor / patch 上游源码（仓库变大，升级要手动合并）
```

这个项目选 1，因为需要的部分很小，而且其中一些逻辑本来就不想沿用上游的探测方式。

## 基准版本

记录基于 `Cargo.lock` 锁定的上游 `main`：

```text
35a2c4c469e745fb2683032b7433fffc8e3e1d83
```

行号会随上游提交变化，下面的位置只用于快速定位，不应当成长期契约。升级后重新运行
“维护检查”里的命令即可。

## 对照表

| 上游项 | 可见性 | 本文件对应 | 关系 |
| --- | --- | --- | --- |
| `PointerList` | `pub(crate)` | `PointerList` | 同名只读重写；错误改成 `String`；不带写回字段 |
| `person_shift` / `name_score` | `pub(crate)` | `PlayerType::shift` + `player_type_of` | 用“类名 → 类型 → layout 偏移”代替打分探测 |
| `read_players` | 公开，但扫完整球员表 | `read_player` | 只读一名球员，不复刻完整 `PlayerSummary` |
| `read_player_details` | 公开，但需要 `&PlayerSummary` | `squad.rs` 的 `SquadPlayer` | 不建 `PlayerSummary`，直接从球队名单对象读 |
| `Session::club_teams` | 公开，但需要 `PlayerIndex` | `squad.rs` 的 `club_teams` | 同样避开完整球员表 |

注意：当前上游没有名为 `read_player` 的私有函数。本文件的 `read_player` 是我们自己起的
名字，用来表示“只读一个球员对象”，不是上游同名的复制。

## `PointerList`

上游 `crates/fmlibre-core/src/transfer.rs` 里：

```rust
pub(crate) struct PointerList
pub(crate) fn read / read_or_empty / read_up_to / len / elements
```

它同时服务于读取和写回（移动、解约等），因此带有 header、`Patches` 等工具不需要的
东西。上游 `lib.rs` 的 `pub use transfer::{...}` 也没有导出它。

### 布局

头部固定 24 字节，三个 `u64`：

```text
+0x00  begin     第一个元素的地址
+0x08  end       最后一个元素之后的地址
+0x10  capacity  已分配空间之后的地址
```

元素是 8 字节指针，数量是 `(end - begin) / 8`。`capacity` 只用于校验，不保存；工具不会
写入，也不使用未用空间。

### 校验

```rust
is_user_pointer(begin)
    && begin <= end
    && end <= capacity
    && (end - begin).is_multiple_of(8)
    && (capacity - begin).is_multiple_of(8)
    && capacity - begin <= 8 * longest
```

- 起止地址必须是有序的用户态指针；
- 长度按 8 字节对齐；
- 总容量不超过 `LONGEST_LIST = 2000`。

上限是防御性的。真实球队名单远小于这个数；没有上限时，一个坏指针可能导致一次巨大的
读取。

### 返回值

- `Ok(Some(list))`：头部像一个有效列表；
- `Ok(None)`：头部能读，但内容不像列表；
- `Err(...)`：连 24 字节都读不出。

调用方把 `None` 当作“没有子对象”，把 `Err` 当作地址或 layout 有问题。

### 为什么不用公开的替代

`Session::club_teams` 虽然是公开的，但它需要 `PlayerIndex`，而 `PlayerIndex` 来自完整
球员表。用它就回到“扫描总表再过滤”，违反定向读取的目标。

## 球员

### RTTI 类名

游戏里至少有两种球员对象：

```text
.?AVACTUAL_PLAYER@db@@                普通球员
.?AVACTUAL_PLAYER_AND_NON_PLAYER@db@@ 球员兼教练
```

它们的人员区块位置不同。普通球员从对象开头就是人员区块；球员兼教练的区块后移，当前
layout 给出的候选在 `person_block_shifts` 里。

上游 `crates/fmlibre-core/src/players.rs` 的做法：

```rust
pub(crate) fn person_shift(process: &Process, p: &PlayerLayout, object: u64) -> u64
pub(crate) fn name_score(...) -> u32
```

`person_shift` 在候选偏移里挑“姓名解码得分最高”的一个。这里改用对象类名：

```rust
fn player_type_of(class: &str) -> Option<PlayerType> {
    if class.ends_with(PLAYER_COACH_CLASS) {
        Some(PlayerType::PlayerCoach)
    } else if class.ends_with(PLAYER_CLASS) {
        Some(PlayerType::Player)
    } else {
        None
    }
}
```

类型再换算成偏移：

```rust
Self::Player => Some(0),
Self::PlayerCoach => layout.person_block_shifts.iter().copied().find(|&shift| shift != 0),
```

数值来自 `person_block_shifts`，没有写死。未知类返回 `None`，由调用方跳过，而不是让打分
逻辑猜。

### `Player`

```rust
pub(crate) struct Player {
    pub uid: u32,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub date_of_birth: Option<FmDate>,
    pub current_ability: u16,
    pub potential_ability: i16,
}
```

只保留这个工具要显示的字段。位置、合同、挂牌状态等都不读，避免为用不到的数据承担失败
风险。

### `read_player`

```rust
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    types: &mut HashMap<u64, Option<PlayerType>>,
    warn: &mut dyn FnMut(String),
) -> Option<Player>
```

流程：

```text
检查用户指针
  → 读对象 vtable
  → 按 vtable 取类型；第一次遇到该类时走 RTTI
  → 类型换算偏移
  → at(offset) 定位字段
  → UID（必须非 0）
  → 生日、CA、PA（任一读不出就放弃）
  → 姓名片段（读不出则留空）
```

`at` 用上游 `PlayerLayout::at`：只有人员区块及之后的字段才加 `shift`，之前的字段不动。
统一加偏移会读错 CA/PA。

PA 用 `as i16` 是补码重新解释：负数表示“潜力是一个范围”，不是数值换算。

姓名指针读不出时当作 0，`read_name_entry` 返回 `None`；姓名缺失不会让整名球员消失，
`squad.rs` 会退回 `UID <uid>`。

### `warn`

读取层不打印。每个跳过的对象和字段都把原因交给调用方传入的 `warn`：

```text
非用户指针、vtable 读不出、未知类、没有偏移     → 放弃对象
UID 为 0 或读不出、生日/CA/PA 读不出            → 放弃对象
```

`squad.rs` 目前把它写到 stderr。保留回调是为了以后能改成日志窗口或随结果返回。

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
| `PointerList` 出现在 `pub use transfer` | 删除本文件的 `PointerList`，改调上游 |
| 出现不需要 `PlayerSummary` 的公开单球员读取 | 删除本文件的字段读取，保留类型映射 |
| 出现公开的“类名 → 类型/偏移”函数 | 删除 `PlayerType` 和 `player_type_of` |
| 出现公开的 human club 定向读取 | 删除 `human.rs` 的指针链 |

每一处删除都不会影响 `tools/`，因为它们只依赖 `Club` 和 `SquadPlayer`。

### 只看编译依赖时的提醒

```powershell
Get-Content target\debug\fm27-human-club.d
```

会列出 `src/` 下所有文件，因为 `lib.rs` 用 `mod` 把它们都编进了库。它回答“编译了哪些
文件”，不回答“执行到哪些函数”。判断后者要从 `use` 和调用链看。

## 如果改为复制上游代码

当前实现是按公开 layout 重写的，不是复制上游私有代码。如果以后选择直接复制，需要：

- 保留 GPL-3.0-or-later 许可与上游署名；
- 记录复制自哪个 commit；
- 在升级上游时对比这些代码的差异。

这也是把差异集中在这个文件的原因：改动边界清楚，升级时不必翻遍整个仓库。
