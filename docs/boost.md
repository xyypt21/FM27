# `boost.rs`

按年龄给人类经理执教球队的年轻球员增加 CA。名单遍历仍由 `squad` 提供，本文件只决定哪些球员改、改到多少。

## `AbilityAges`

```rust
pub struct AbilityAges {
    pub growth_age: u16,
    pub ninety_age: u16,
    pub eighty_age: u16,
    pub seventy_age: u16,
}
```

`AbilityAges` 没有默认值，调用方必须自己给出四个年龄；`fm27-team-ca` 在命令行不带参数时用 `23 / 21 / 19 / 17`。CA 上限只按年龄分档，百分比固定：

| 年龄 | CA 上限 |
| --- | --- |
| 17.0 岁及以下 | PA 的 70% |
| 19.0 岁及以下 | PA 的 80% |
| 21.0 岁及以下 | PA 的 90% |
| 23.0 岁及以下 | PA |
| 超过 23.0 岁 | 不修改 |

年龄先按出生日期和游戏日期算到一位小数（截断，不四舍五入），再和四个整岁上限比较。例如 21.4 岁已经超过 21.0，不再按 90% 处理，而是进入 23 岁档；23.1 岁直接跳过。

四个年龄可以调整，百分比写死。年龄必须满足 `seventy_age <= eighty_age <= ninety_age <= growth_age`，否则 `boost_human_team_abilities` 在扫描前返回错误。

## `boost_human_team_abilities`

```rust
pub fn boost_human_team_abilities(
    session: &Session,
    delta: i16,
    ages: AbilityAges,
) -> Result<usize, String>
```

1. 会话必须以读写方式打开，否则直接报错；
2. 校验年龄顺序，并读取当前游戏日期；
3. 用 `squad::human_team_objects` 拿到全部球员对象；
4. 逐个读取球员，调用 `age_in_tenths` 算出年龄（单位十分之一年，截断到一位小数）；年龄不在 10.0 到 100.0 之间时由该函数返回错误；超过 `growth_age` 的直接跳过；
5. 按年龄取 PA 的固定比例作为 CA 上限；
6. 把 CA 增加 `delta`，不超过上限；CA 本来已经高于上限时保持不变；
7. 有变化才写回，返回实际改动的球员数。

```rust
let age = age_in_tenths(player.date_of_birth, today)
    .map_err(|error| format!("player {}: {error}", player.uid))?;
let Some(ceiling) = ages.ceiling(age, player.potential_ability) else {
    continue;
};
let after = if delta >= 0 {
    (before + i32::from(delta))
        .min(i32::from(ceiling))
        .max(before)
} else {
    (before + i32::from(delta)).max(0)
} as u16;
```

`fm27-team-ca` 调用它时 `delta` 是 `1`，`ages` 默认是 23/21/19/17，也可以从命令行覆盖。

## `age_in_tenths`

```rust
fn age_in_tenths(date_of_birth: FmDate, today: FmDate) -> Result<u32, String>
```

年龄以十分之一年为单位，截断到一位小数。用已满整岁加上“今年生日到今天”的天数除以当年天数（365 或 366）；生日还没到时补一整年。年龄不在 10.0 到 100.0 之间时返回错误，出生日期晚于游戏日期也会落在这个范围外并报错。调用方在错误信息前补上球员 UID。差一天满 23 岁算 22.9 岁，不会进位成 23.0。

## 必要性

写回和读取分开：

- `squad` 只负责沿指针找到名单里的球员；
- `boost` 只负责年龄规则、CA/PA 上限和写回；
- 以后调整年龄档位或增加别的成长规则时，不用改球队和名单的读取逻辑。
