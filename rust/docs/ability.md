# `ability.rs`

CA/PA/年龄校验、年龄计算和 CA 写入。它依赖 `players.rs` 的 `Player` 类型和 `session.rs` 的底层读写，不依赖协议层。

## 取值范围

```rust
const ABILITY_MAX: u16 = 200;
const AGE_MAX: u16 = 100;

pub(crate) fn check_ability(value: u16) -> Result<(), String>
pub(crate) fn check_age(age: u16) -> Result<u16, String>
```

- `check_ability`：范围 `1..=200`，用于 CA、PA 和写回的新 CA；
- `check_age`：`age` 是十分之一年，检查 `1.0..=100.0`，通过后返回 `u16`。

## `validate_abilities`

```rust
pub(crate) fn validate_abilities(
    current_ability: u16,
    potential_ability: u16,
) -> Result<(), String>
```

依次检查 CA、PA 都在 `1..=200`，再检查 CA 不高于 PA。读取球员时由 `players.rs` 调用，保证不显示、不写回明显错误的能力值。

## 年龄计算

```rust
const DAYS_PER_YEAR: i32 = 365;

pub(crate) fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> Result<u16, String>
```

年龄以十分之一年为单位，截断到一位小数。已满整岁直接用上游的 `FmDate::age_on`；今年生日用 `FmDate::plus_years` 算，2 月 29 日在非闰年会自动落到 2 月 28 日，不会构造不存在的日期。

不足一年的部分按“今年生日到今天”的天数计算，并且统一按每年 365 天折算，不区分闰年。这个近似只影响小数部分，显示到一位小数时误差可接受。中间用 `i32`，最后交给 `check_age`，所以输出是已经校验过的 `u16`。出生日期晚于游戏日期时 `age_on` 返回 `None`，这里转成错误。差一天满 23 岁算 22.9 岁，不会进位成 23.0。

## `write_player_ability`

```rust
pub(crate) fn write_player_ability(
    session: &Session,
    player: &Player,
    new_ca: u16,
) -> Result<(), String>
```

用 `Player` 里读到的地址和人员区块偏移定位字段：`player.address` 是对象地址，`player.kind` 是偏移，`None` 表示灰人。写入按顺序做四步：

1. 确认会话有写权限，`new_ca` 在 `1..=200`；
2. 用 `player.kind` 选择人员区块偏移，`None` 表示灰人；
3. 读 PA，`new_ca` 不能高于 PA；
4. 写入后回读，必须等于 `new_ca`。

任一步失败都返回 `Err`，不写入或不做第二次尝试。PA 检查是最后一道保险：即使 Python 的增长规则算错，也不会把 CA 写到 PA 以上。PA 仍在写入前重新读取，不用 `player.potential_ability`，避免预览后 PA 变化。

桥的地址由 Python 保存，写入前 Python 会比较游戏日期和存档计数，跨月或读档会要求重新预览。写入本身不校验 UID、旧 CA，也不再重新读 RTTI 类名；预览和写入在同一次 CLI 流程里，间隔很短。

CA 位于人员区块之前，`p.at` 不会给它加 `shift`，所以普通球员和球员兼教练的 CA 地址规则相同。桥在写入前一定会用 `connect_writable` 建立读写会话，这里实际不会遇到只读会话；`can_write` 检查仍然保留，防止调用顺序被改坏。
