# `players.rs`

把一个球员对象地址变成工具需要的字段：UID、姓名、年龄、CA、PA。本文件是本仓库自己的读取逻辑，不是上游副本；上游私有代码的副本在 [upstream.rs](../src/upstream.rs)。

## `Player`

```rust
pub struct Player {
    pub name: String,
    pub uid: u32,
    pub address: u64,
    pub age: u16,
    pub current_ability: u16,
    pub potential_ability: u16,
}
```

只保留这个工具要显示的字段。位置、合同、挂牌状态等都不读，避免为用不到的数据承担失败风险。字段都不是 `Option`：这些信息只要有一项读不出，这名球员就无法可靠显示，`read_player` 直接返回 `Err`。

`address` 是球员对象地址，只在当前进程内有效；`write_current_ability` 用它写回 CA。`age` 的单位是十分之一年，例如 `230` 表示 23.0 岁。库只返回这个整数，`23.0` 这样的显示文本由工具自己格式化。

`Player` 同时是库对外的球员类型，`squad` 直接返回它，不再另建一套字段相同的输出结构。

## `read_player`

```rust
pub(crate) fn read_player(session: &Session, object: u64) -> Result<Option<Player>, String>
```

类名不对、类名读不出、任一字段读不出，都返回 `Err`。灰人返回 `Ok(None)`，由调用方跳过。`read_u16` / `read_u32` / `read_u64` 已经带地址信息，直接 `?` 向上传，不再为每个字段包一层错误文本。

### 按类名归类

```rust
const PLAYER_CLASS: &str = "db::ACTUAL_PLAYER";
const PLAYER_COACH_CLASS: &str = "db::ACTUAL_PLAYER_AND_NON_PLAYER";
const VIRTUAL_PLAYER_CLASS: &str = "db::VIRTUAL_PLAYER";

pub(crate) enum PlayerKind {
    Actual,
    Coach,
    Virtual,
}

pub(crate) fn player_kind(session: &Session, object: u64) -> Result<PlayerKind, String>
```

`player_kind` 先读 RTTI 类名，把对象归成三类：

- `db::ACTUAL_PLAYER`：普通球员，`PlayerKind::Actual`，人员区块偏移 0；
- `db::ACTUAL_PLAYER_AND_NON_PLAYER`：球员兼教练，`PlayerKind::Coach`，偏移 `0xF8`；
- `db::VIRTUAL_PLAYER`：虚拟球员（灰人），`PlayerKind::Virtual`；没有真实能力字段。

`read_player` 和 `write_current_ability` 都先调用它：

```rust
let Some(shift) = player_kind(session, object)?.shift() else {
    return Ok(None);
};
```

`PlayerKind::shift` 返回 `Actual` / `Coach` 的偏移，对 `Virtual` 返回 `None`。`read_player` 遇到 `None` 直接返回 `Ok(None)`，所以灰人不会读字段；`write_current_ability` 不应收到灰人，收到时返回错误。

类名读不出、或其他类，`player_kind` 返回 `Err`，错误文本带上对象地址和实际类名。名单里出现非球员对象说明名单和读取逻辑不匹配，应当让工具报错，而不是悄悄少人。

类和 layout 一样绑定当前 build，版本变化时要一起核对。`shift` 来自 layout 的 `person_block_shifts = [0x0, 0xF8]`，不是写死的猜测。

### 虚拟球员

关联球队名单里可能出现 `db::VIRTUAL_PLAYER`（灰人）。`player_kind` 把它归为 `PlayerKind::Virtual`，`PlayerKind::shift` 返回 `None`，`read_player` 直接返回 `Ok(None)`：

```rust
let Some(shift) = player_kind(session, object)?.shift() else {
    return Ok(None);
};
```

跳过逻辑集中在 `players.rs`，`squad` 和 `boost` 只需要处理 `read_player` 返回的 `Option`。`read_player` 仍然对真正的未知类报错。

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

这些字段读不出时 `read_player` 直接返回 `Err`，整次读取终止。年龄由 `age_in_tenths` 交给 `lib` 的 `check_age` 检查，CA、PA 用 `lib` 的 `check_ability` 检查，`CA <= PA` 在 `players.rs` 里比较。

### 取值范围

```rust
fn validate_abilities(current_ability: u16, potential_ability: u16) -> Result<(), String>
```

- 年龄由 `age_in_tenths` 调用 `lib::check_age` 检查，必须在 `1.0..=100.0` 岁，也就是 `10..=1000` 个十分之一年；
- CA 和 PA 都调用 `lib::check_ability`，必须在 `1..=200`；
- CA 不能高于 PA。

`validate_abilities` 留在 `players.rs`，只负责组合这两项检查；`lib` 只保留单值的 `check_ability`。任一条不满足都返回错误，错误信息前会补上球员 UID。超出范围说明对象布局或字段偏移不对，继续显示或写入会把错误的数据当成能力值。

姓名：

```rust
let first_name = read_name_entry(process, read_u64(process, at(p.first_name))?)
    .ok_or_else(|| format!("player object {object:#x}: could not read the first name"))?;
let last_name = read_name_entry(process, read_u64(process, at(p.last_name))?)
    .ok_or_else(|| format!("player object {object:#x}: could not read the last name"))?;
```

指针读取失败时直接沿用 `read_u64` 的地址错误；`read_name_entry` 返回 `None` 才补一条读不出名字的错误。

两个名字读完后，在返回 `Player` 时用空格连接成 `name`。

生日和年龄：

```rust
let date_of_birth = FmDate::from_raw(birth_day, birth_year)
    .ok_or_else(|| format!("player object {object:#x}: the date of birth is empty"))?;
let today = session
    .game_date()
    .ok_or("the in-game date was not found")?;
let age = age_in_tenths(date_of_birth, today)
    .map_err(|error| format!("player {uid}: {error}"))?;
validate_abilities(current_ability, potential_ability)
    .map_err(|error| format!("player {uid}: {error}"))?;
```

`FmDate::from_raw` 返回 `Option`，游戏没设置日期时按错误处理。出生日期不会出现在 `Player` 里，只在这里参与年龄计算。

### `age_in_tenths`

```rust
fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> Result<u16, String>
```

年龄以十分之一年为单位，截断到一位小数。已满整岁直接用上游的 `FmDate::age_on`，不再自己比较月日、减一整年；今年生日用 `FmDate::plus_years` 算，2 月 29 日在非闰年会自动落到 2 月 28 日，不会构造不存在的日期。不足一年的部分按“今年生日到今天”的天数计算，并且统一按每年 365 天折算，不区分闰年。这个近似只影响小数部分，显示到一位小数时误差可接受。中间用 `i32`，最后交给 `lib::check_age`，所以输出是已经校验过的 `u16`。出生日期晚于游戏日期时 `age_on` 直接返回 `None`，这里转成错误。差一天满 23 岁算 22.9 岁，不会进位成 23.0。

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
let Some(shift) = player_kind(session, object)?.shift() else {
    return Err(format!(
        "player object {object:#x}: virtual players have no ability fields"
    ));
};
write_u16(&session.process, object + p.at(p.current_ability, shift), ability)
```

先做和读取一样的类名校验，再把 2 字节的 CA 写回原位置。CA 位于人员区块之前，`p.at` 不会给它加 `shift`，所以普通球员和球员兼教练的 CA 地址规则相同。

写入要求 `session` 由 `connect_writable` 打开；只读会话会在 `write_u16` 里被上游拒绝。

## `write_player_ability`

```rust
pub fn write_player_ability(
    session: &Session,
    object: u64,
    expected_uid: u32,
    expected_ca: u16,
    new_ca: u16,
) -> Result<(), String>
```

供桥和以后的图形界面使用。调用方通常先读到一份名单，过一段时间再把计划写回；这时不能假设地址上还是同一个人。写入按顺序做五步：

1. 确认会话有写权限，`new_ca` 在 `1..=200`；
2. 用 `player_kind` 确认对象仍是普通球员或球员兼教练；
3. 读地址上的 UID，必须等于 `expected_uid`；
4. 读地址上的 CA，必须等于 `expected_ca`，也就是计划时的旧值；
5. 写入后回读，必须等于 `new_ca`。

任一步失败都返回 `Err`，不写入或不做第二次尝试。UID 和 CA 的校验是分开的：UID 对上但 CA 变了，说明计划已经过期，重新读名单即可；UID 对不上，说明地址被复用，必须丢弃整份计划。

`write_current_ability` 仍然是 CLI 内部用的快速路径，不做这些校验；CLI 的读取和写入在同一次调用里完成，且失败就退出。桥用这个带校验的版本，避免 Python 保存的地址和旧 CA 过期后写错人。

## 必要性

上游公开了 `PlayerLayout::at`、`read_name_entry`、`FmDate::from_raw` 这些零件，也公开了 `read_players` / `read_player_details`。但前者要扫完整球员表，后者要先有 `PlayerSummary`；工具只需要球队名单里的单个对象。

这里只做上游没有提供的部分：用 RTTI 类名确认对象类型并选偏移，再按字段定位、读取 PA 和计算年龄。类名不对或字段读不出都返回 `Err`。上游如果以后提供不需要全表的公开单球员读取，可以删掉本文件的字段读取，保留 `Player` 作为输出类型。
