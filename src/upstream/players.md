# `players.rs`

把一个球员对象地址变成工具需要的字段：UID、姓名片段、生日、CA、PA。

## 球员类型

游戏里至少有两种球员对象：

```text
.?AVACTUAL_PLAYER@db@@                普通球员
.?AVACTUAL_PLAYER_AND_NON_PLAYER@db@@ 球员兼教练
```

它们的人员区块位置不同。普通球员从对象开头就是人员区块；球员兼教练的区块后移，当前
layout 给出的候选在 `person_block_shifts` 里。

```rust
pub(crate) enum PlayerType {
    Player,
    PlayerCoach,
}
```

`PlayerType::shift` 把类型换算成偏移：

```rust
Self::Player => Some(0),
Self::PlayerCoach => layout.person_block_shifts.iter().copied().find(|&shift| shift != 0),
```

代码不写死 `0xF8`。具体数值由上游 layout 提供，版本变化时只改上游数据，不改这里。

类型不是靠“合同能不能读出来”猜的，而是读对象开头 vtable 的 RTTI 类名：

```rust
fn player_type_for_class(session: &Session, object: u64) -> Option<PlayerType> {
    let class = rtti::class_of(&session.process, &session.plugin, object)?;
    player_type_of(&class).filter(|player_type| player_type.shift(&session.layout.player).is_some())
}
```

`player_type_of` 是纯函数，只比类名后缀，可以直接单测。未知类返回 `None`，调用方跳过，
不会把别的类当成球员硬读。

## `Player`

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

## `read_player`

```rust
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    types: &mut HashMap<u64, Option<PlayerType>>,
    warn: &mut dyn FnMut(String),
) -> Option<Player>
```

### 类型缓存

```rust
let class = process.read_u64(object)?;
let player_type = *types.entry(class).or_insert_with(|| player_type_for_class(session, object))?;
```

对象开头是 vtable 地址，用它当缓存键：

- 第一次遇到某个类，走 RTTI 解析；
- 之后同类球员直接命中；
- 连 `None` 也缓存，未知类不会重复解析。

缓存每次读取名单新建，不跨存档保存。游戏重载后地址会变，不能复用。

### `at`

```rust
let at = |offset: u64| object + p.at(offset, shift);
```

`PlayerLayout::at` 由上游提供，规则是：只有人员区块及之后的字段才加 `shift`，之前的字段
不动。统一加偏移会读错 CA/PA 这类位于区块前部的字段。

### 必读字段

```rust
let uid = ...;          // 读不出或为 0：放弃
let birth_day/year ...; // 读不出：放弃
let current_ability = ...; // 读不出：放弃
let potential_ability = ...; // 读不出：放弃
```

这些字段缺失时，这名球员无法可靠地显示或写回，所以返回 `None`。

生日：

```rust
let date_of_birth = FmDate::from_raw(birth_day, birth_year);
```

`FmDate::from_raw` 自己返回 `Option`。游戏没设置日期时字段是 `None`，球员仍然保留；
字节读不出才放弃。

PA：

```rust
potential_ability: potential_ability as i16,
```

PA 是 2 字节。负数表示“潜力是一个范围”，`as i16` 是按补码重新解释，不是数值换算。

### 可选字段

```rust
let u64_at = |offset: u64| process.read_u64(at(offset)).unwrap_or(0);
first_name: read_name_entry(process, u64_at(p.first_name)),
last_name: read_name_entry(process, u64_at(p.last_name)),
```

姓名指针读不出时当作 0，`read_name_entry` 返回 `None`。姓名缺失不应该让整名球员消失，
`SquadPlayer` 会退回 `UID <uid>`。

### `warn`

读取层不打印。每个跳过的对象和字段都把原因交给调用方传入的 `warn`：

```text
非用户指针、vtable 读不出、未知类、没有偏移     → 放弃对象
UID 为 0 或读不出、生日/CA/PA 读不出            → 放弃对象
```

`squad.rs` 目前把它写到 stderr。保留回调是为了以后能改成日志窗口或随结果返回，而不必
在每个字段处改打印方式。

## 必要性

上游公开了这些零件：

```text
rtti::class_of
PlayerLayout::at
PlayerLayout::person_block_shifts
read_name_entry
FmDate::from_raw
```

但上游把 `person_shift` / `name_score` 留在 `pub(crate)`，而且它们用打分探测人员区块
偏移；公开的 `read_players` 则要扫完整球员表。这些工具需要的是“类名 → 类型 → layout
偏移”的确定性路径，所以：

- 复用上游的 RTTI、layout、文本读取；
- 自己保留不到 20 行的类型映射；
- 字段读取只按 `at` 做定向读取。

与上游同名实现的逐项对照、以及上游公开后该删哪一段，见 [mod.md](mod.md)。
