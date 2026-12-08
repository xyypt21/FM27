# `players.rs`

把一个球员对象地址变成工具需要的字段：UID、姓名片段、生日、CA、PA。本文件是本仓库自己的读取逻辑，不是上游副本；上游私有代码的副本在 [upstream.rs](../src/upstream.rs)。

## `Player`

```rust
pub(crate) struct Player {
    pub uid: u32,
    pub first_name: String,
    pub last_name: String,
    pub date_of_birth: FmDate,
    pub current_ability: u16,
    pub potential_ability: u16,
}
```

只保留这个工具要显示的字段。位置、合同、挂牌状态等都不读，避免为用不到的数据承担失败风险。字段都不是 `Option`：这些信息只要有一项读不出，这名球员就无法可靠显示，`read_player` 直接返回 `Err`。

## `read_player_uid`

```rust
pub(crate) fn read_player_uid(session: &Session, object: u64) -> Result<u32, String>
```

只做类名校验和 UID 读取，给 `boost_player_ability` 在名单里按 UID 找对象用。不读姓名、生日、CA、PA，避免无关字段出错影响查找。

## `read_player`

```rust
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Player, String>
```

类名不对、类名读不出、任一字段读不出，都返回 `Err`。`read_u16` / `read_u32` / `read_u64` 已经带地址信息，直接 `?` 向上传，不再为每个字段包一层错误文本。

### 按类名选偏移

```rust
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";
const PLAYER_COACH_CLASS: &str = "db::ACTUAL_PLAYER_AND_NON_PLAYER";

fn shift_of(session: &Session, object: u64) -> Result<u64, String>
```

`read_player`、`read_player_uid` 和 `write_current_ability` 都先调用 `shift_of`：

```rust
let class = class_of(process, &session.plugin, object)
    .ok_or_else(|| format!("player object {object:#x}: could not read the class"))?;
if class == mangled(PLAYER_CLASS) {
    return Ok(0);
}
if class == mangled(PLAYER_COACH_CLASS) {
    return Ok(0xF8);
}
Err(format!("player object {object:#x} has an unexpected class {class}"))
```

先用 RTTI 读对象的类名，再按类决定人员区块偏移：

- `db::ACTUAL_PLAYER`：普通球员，人员区块用 layout 的基础偏移，`shift` 为 0；
- `db::ACTUAL_PLAYER_AND_NON_PLAYER`：球员兼教练，人员区块前面多一块，`shift` 为 `0xF8`；
- 其他类：返回 `Err`，错误文本带上对象地址和实际类名。

类名读不出也返回 `Err`。名单里出现非球员对象说明名单和读取逻辑不匹配，应当让工具报错，而不是悄悄少人。

类和 layout 一样绑定当前 build，版本变化时要一起核对。`shift` 来自 layout 的 `person_block_shifts = [0x0, 0xF8]`，不是写死的猜测。

### `at`

```rust
let at = |offset: u64| object + p.at(offset, shift);
```

`PlayerLayout::at` 由上游提供，规则是：只有人员区块及之后的字段才加 `shift`，之前的字段不动。

CA 位于人员区块之前，偏移是 `PlayerLayout::current_ability`，所以对普通球员和球员兼教练是同一个位置；统一给所有字段加 `0xF8` 会把 CA/PA 读错。`at` 按字段位置决定是否加偏移，正是为了避免这一点。

### 必读字段

```rust
let uid = read_u32(process, at(p.uid))?;
let current_ability = read_u16(process, at(p.current_ability))?;
let potential_ability = read_u16(process, at(p.potential_ability))?;
```

这些字段读不出时 `read_player` 直接返回 `Err`，整次读取终止。CA 和 PA 读出来后还会检查是否在 1 到 200 之间。

### 取值范围

```rust
if !(1..=200).contains(&current_ability) {
    return Err(format!(
        "player object {object:#x}: current ability {current_ability} is outside 1..=200"
    ));
}
if !(1..=200).contains(&potential_ability) {
    return Err(format!(
        "player object {object:#x}: potential ability {potential_ability} is outside 1..=200"
    ));
}
```

CA 和 PA 都只接受 1 到 200。超出这个范围说明对象布局或字段偏移不对，继续显示或写入会把错误的数据当成能力值。

姓名：

```rust
let first_name = read_name_entry(process, read_u64(process, at(p.first_name))?)
    .ok_or_else(|| format!("player object {object:#x}: could not read the first name"))?;
let last_name = read_name_entry(process, read_u64(process, at(p.last_name))?)
    .ok_or_else(|| format!("player object {object:#x}: could not read the last name"))?;
```

指针读取失败时直接沿用 `read_u64` 的地址错误；`read_name_entry` 返回 `None` 才补一条读不出名字的错误。

生日：

```rust
let date_of_birth = FmDate::from_raw(birth_day, birth_year)
    .ok_or_else(|| format!("player object {object:#x}: the date of birth is empty"))?;
```

`FmDate::from_raw` 返回 `Option`，游戏没设置日期时按错误处理。

PA：

```rust
potential_ability,
```

PA 是 2 字节，按 `u16` 原样保存，不做符号转换。

## `write_current_ability`

```rust
pub(crate) fn write_current_ability(
    session: &Session,
    object: u64,
    ability: u16,
) -> Result<(), String>
```

```rust
let shift = shift_of(session, object)?;
write_u16(&session.process, object + p.at(p.current_ability, shift), ability)
```

先做和读取一样的类名校验，再把 2 字节的 CA 写回原位置。CA 位于人员区块之前，`p.at` 不会给它加 `shift`，所以普通球员和球员兼教练的 CA 地址规则相同。

写入要求 `session` 由 `connect_writable` 打开；只读会话会在 `write_u16` 里被上游拒绝。

## 必要性

上游公开了 `PlayerLayout::at`、`read_name_entry`、`FmDate::from_raw` 这些零件，也公开了 `read_players` / `read_player_details`。但前者要扫完整球员表，后者要先有 `PlayerSummary`；工具只需要球队名单里的单个对象。

这里只做上游没有提供的部分：用 RTTI 类名确认对象类型并选偏移，再按字段定位、读取 PA。类名不对或字段读不出都返回 `Err`。上游如果以后提供不需要全表的公开单球员读取，可以删掉本文件的字段读取，保留 `Player` 作为输出类型。
