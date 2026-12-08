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
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    warn: &mut dyn FnMut(String),
) -> Option<Player>
```

### 固定偏移

```rust
let at = |offset: u64| object + p.at(offset, 0);
```

球队名单里的都是普通球员，人员区块使用 layout 的基础偏移。上游的 `person_block_shifts` 还包含 `0xF8`，那是球员兼教练的对象；这个工具不读取那类对象，所以不做探测，也不按 vtable 缓存。

### `at`

```rust
let at = |offset: u64| object + p.at(offset, 0);
```

`PlayerLayout::at` 由上游提供，规则是：只有人员区块及之后的字段才加 `shift`，之前的字段不动。统一加偏移会读错 CA/PA 这类位于区块前部的字段。这里 `shift` 固定为 0，等价于直接用 layout 的原始偏移。

### 必读字段

```rust
let uid = ...;                 // 读不出或为 0：放弃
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

### `warn`

读取层不打印。每个跳过的对象和字段都把原因交给调用方传入的 `warn`：

```text
非用户指针                         → 放弃对象
UID 为 0 或读不出、生日/CA/PA 读不出 → 放弃对象
```

`squad.rs` 目前把它写到 stderr。保留回调是为了以后能改成日志窗口或随结果返回，而不必在每个字段处改打印方式。

## 必要性

上游公开了 `PlayerLayout::at`、`read_name_entry`、`FmDate::from_raw` 这些零件，也公开了 `read_players` / `read_player_details`。但前者要扫完整球员表，后者要先有 `PlayerSummary`；工具只需要球队名单里的单个对象。

这里只做上游没有提供的部分：从单个对象按固定偏移定位字段、解释 PA、把异常交给调用方。上游如果以后提供不需要全表的公开单球员读取，可以删掉本文件的字段读取，保留 `Player` 作为输出类型。
