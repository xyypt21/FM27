# `ability.rs`

底层内存读写、CA/PA/年龄校验和年龄计算。它不依赖本 crate 的其他模块，是 [players.md](players.md) 和 [human.md](human.md) 的公共底层；CA 写入在 `players.rs`。

## 定宽内存读写

```rust
pub(crate) fn read_u16(process: &Process, at: u64) -> Result<u16, String>
pub(crate) fn read_u32(process: &Process, at: u64) -> Result<u32, String>
pub(crate) fn read_u64(process: &Process, at: u64) -> Result<u64, String>
pub(crate) fn write_u16(process: &Process, at: u64, value: u16) -> Result<(), String>
```

`players` 和 `human` 读取游戏字段都通过这四个函数。上游的 `Process` 方法返回 `fmlibre_mem::Error`，这里集中转成带地址的 `String`，失败时统一为：

```text
could not read 0x<地址>: <上游错误>
```

`read_u16` 多做一步：上游没有 `read_u16`，只提供 `read_bytes`，所以这里读 2 字节后按小端拼成 `u16`。

`write_u16` 只给 `players::write_player_ability` 用，写失败时输出 `could not write 0x<地址>: <上游错误>`。写入只发生在 `bridge` 临时打开的读写会话里，且上游只允许写堆数据。

宽度不能互换：用 `read_u64` 读 UID 会把后面的字段也读进来，用 `read_u32` 读指针会截断。`upstream.rs` 是上游逐字副本，仍直接调用 `Process` 的方法，不使用这些函数。

## 能力校验

```rust
const ABILITY_MAX: u16 = 200;
const AGE_MAX: u16 = 100;

pub(crate) fn check_ability(value: u16) -> Result<(), String>
pub(crate) fn check_age(age: u16) -> Result<u16, String>
pub(crate) fn validate_abilities(current_ability: u16, potential_ability: u16) -> Result<(), String>
```

- `check_ability`：范围 `1..=200`，用于 CA、PA 和写回的新 CA；
- `check_age`：`age` 是十分之一年，检查 `1.0..=100.0`，通过后返回 `u16`；
- `validate_abilities`：依次检查 CA、PA 都在 `1..=200`，再检查 CA 不高于 PA。

读取球员时由 `players::read_player` 调用，写回时由 `players::write_player_ability` 调用，保证不显示、不写入明显错误的能力值。

## 年龄计算

```rust
const DAYS_PER_YEAR: i32 = 365;

pub(crate) fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> Result<u16, String>
```

年龄以十分之一年为单位，截断到一位小数。已满整岁直接用上游的 `FmDate::age_on`；今年生日用 `FmDate::plus_years` 算，2 月 29 日在非闰年会自动落到 2 月 28 日，不会构造不存在的日期。

不足一年的部分按“今年生日到今天”的天数计算，并且统一按每年 365 天折算，不区分闰年。这个近似只影响小数部分，显示到一位小数时误差可接受。中间用 `i32`，最后交给 `check_age`，所以输出是已经校验过的 `u16`。出生日期晚于游戏日期时 `age_on` 返回 `None`，这里转成错误。差一天满 23 岁算 22.9 岁，不会进位成 23.0。

## 与相邻模块的分工

```text
ability.rs   内存读写、数值校验、年龄计算
players.rs   单个球员的字段读取和 CA 写入
human.rs     主控俱乐部 → 球队 → 球员名单
```

`ability.rs` 是最底层，不知道 `Player`、俱乐部或球队；`players.rs` 只组合这些原语读取单个球员，`human.rs` 只负责名单展开。增长规则在 Python 里，见 [../../python/docs/boost.md](../../python/docs/boost.md)。
