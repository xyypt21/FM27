# `players.rs`

把一个球员对象地址变成工具需要的字段：UID、姓名片段、生日、CA、PA。本文件是本仓库自己的读取逻辑，不是上游副本；上游私有代码的副本在 [upstream.rs](upstream.rs)。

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

只保留这个工具要显示的字段。位置、合同、挂牌状态等都不读，避免为用不到的数据承担失败风险。

## `read_player`

```rust
pub(crate) fn read_player(session: &Session, object: u64) -> Option<Player>
```

### 类名校验

```rust
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";

if class_of(process, &session.plugin, object).as_deref() != Some(mangled(PLAYER_CLASS).as_str()) {
    return None;
}
```

先用 RTTI 确认对象是普通球员 `db::ACTUAL_PLAYER`。球队名单里正常都是这个类；指针指到别的对象、或对象不可读时，`class_of` 返回 `None`，直接跳过。类和 layout 一样绑定当前 build，版本变化时要一起核对。

CA 位于人员区块之前，偏移是 `PlayerLayout::current_ability`，不随类或偏移变化；类名校验只是保证这个对象确实可以按球员 layout 读取。UID、姓名、生日等字段也各用 layout 里的固定偏移。

### 固定偏移

```rust
let at = |offset: u64| object + p.at(offset, 0);
```

普通球员的人员区块使用 layout 的基础偏移。上游的 `person_block_shifts` 还包含 `0xF8`，那是球员兼教练的对象；这个工具只接受 `db::ACTUAL_PLAYER`，不支持那类对象，所以不做探测，也不按 vtable 缓存。

### `at`

```rust
let at = |offset: u64| object + p.at(offset, 0);
```

`PlayerLayout::at` 由上游提供，规则是：只有人员区块及之后的字段才加 `shift`，之前的字段不动。统一加偏移会读错 CA/PA 这类位于区块前部的字段。这里 `shift` 固定为 0，等价于直接用 layout 的原始偏移。

### 必读字段

```rust
let uid = ...;                 // 读不出：放弃
let birth_day/year ...;        // 读不出：放弃
let current_ability = ...;     // 读不出：放弃
let potential_ability = ...;   // 读不出：放弃
```

这些字段缺失时，这名球员无法可靠地显示，所以返回 `None`。

生日：

```rust
let date_of_birth = FmDate::from_raw(birth_day, birth_year);
```

`FmDate::from_raw` 自己返回 `Option`。游戏没设置日期时字段是 `None`，球员仍然保留；字节读不出才放弃。

PA：

```rust
potential_ability: potential_ability as i16,
```

PA 是 2 字节。负数表示“潜力是一个范围”，`as i16` 是按补码重新解释，不是数值换算。

### 可选字段

```rust
let u64_at = |offset: u64| read_u64(process, at(offset)).unwrap_or(0);
first_name: read_name_entry(process, u64_at(p.first_name)),
last_name: read_name_entry(process, u64_at(p.last_name)),
```

姓名指针读不出时当作 0，`read_name_entry` 返回 `None`。姓名缺失不应该让整名球员消失，`squad.rs` 会退回 `UID <uid>`。

## 必要性

上游公开了 `PlayerLayout::at`、`read_name_entry`、`FmDate::from_raw` 这些零件，也公开了 `read_players` / `read_player_details`。但前者要扫完整球员表，后者要先有 `PlayerSummary`；工具只需要球队名单里的单个对象。

这里只做上游没有提供的部分：用 RTTI 类名确认对象是球员，再按固定偏移定位字段、解释 PA，读不出的对象返回 `None`。上游如果以后提供不需要全表的公开单球员读取，可以删掉本文件的字段读取，保留 `Player` 作为输出类型。
