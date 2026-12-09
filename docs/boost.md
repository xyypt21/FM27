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

`AbilityAges` 没有默认值，调用方必须自己给出四个年龄；默认年龄档是 `23 / 21 / 19 / 17`。CA 上限只按年龄分档，百分比固定：

| 年龄 | CA 上限 |
| --- | --- |
| 17.0 岁及以下 | PA 的 70% |
| 19.0 岁及以下 | PA 的 80% |
| 21.0 岁及以下 | PA 的 90% |
| 23.0 岁及以下 | PA |
| 超过 23.0 岁 | 不修改 |

年龄由 [players.md](players.md) 在读取球员时按出生日期和游戏日期算好（单位十分之一年，截断到一位小数），这里直接和四个整岁上限比较。例如 21.4 岁已经超过 21.0，不再按 90% 处理，而是进入 23 岁档；23.1 岁直接跳过。

四个年龄可以调整，百分比写死。每个年龄必须在 `1..=100` 内，并且满足 `seventy_age <= eighty_age <= ninety_age <= growth_age`。

## `validate_boost`

```rust
pub fn validate_boost(delta: u16, ages: AbilityAges) -> Result<AbilityAges, String>
```

增 CA 的两个输入集中在这里校验：

- `delta` 必须在 `1..=200`；
- 四个年龄都在 `1..=100`；
- `seventy_age <= eighty_age <= ninety_age <= growth_age`。

`delta` 用 `lib` 的 `check_ability`，四个整年年龄先乘 10 再用 `check_age`，和 `players.rs` 读球员时的 CA/PA、年龄校验共用同一套范围。通过后原样返回年龄档。`boost_human_team_abilities` 和 `fm27-month-ca` 都走这一个入口，参数不合法时在扫描或读取内存前就报错，不需要各自重复范围判断。

## `plan_human_team_abilities`

```rust
pub fn plan_human_team_abilities(
    session: &Session,
    delta: u16,
    ages: AbilityAges,
) -> Result<Vec<PlannedChange>, String>
```

只算不写：

1. 用 `validate_boost` 校验 `delta` 和年龄档；
2. 用 `squad::human_team_players` 拿到全部球员；
3. `Player::age` 已经在 `players.rs` 里算好并检查过范围，超过 `growth_age` 的直接跳过；
4. 按年龄取 PA 的固定比例作为 CA 上限；
5. 把 CA 增加 `delta`（`1..=200`)，不超过上限；CA 本来已经高于上限时不进入计划；
6. 返回 `Vec<PlannedChange>`，每条包含 UID、姓名、地址、当前 CA、预计 CA、PA。

```rust
pub struct PlannedChange {
    pub uid: u32,
    pub name: String,
    pub address: u64,
    pub age: u16,
    pub current_ability: u16,
    pub new_ca: u16,
    pub potential_ability: u16,
}
```

不需要写权限，只读会话即可；适合 `--preview` 这种只看不改的场景。

## `boost_human_team_abilities`

```rust
pub fn boost_human_team_abilities(
    session: &Session,
    delta: u16,
    ages: AbilityAges,
) -> Result<usize, String>
```

1. 会话必须以读写方式打开，否则直接报错；
2. 复用 `plan_human_team_abilities` 算出要改哪些球员、改到多少；
3. 逐个写回 CA，返回实际改动的球员数。

CA、`delta` 和上限都是 `u16`。校验后 CA 和 `delta` 都不超过 200，相加不会溢出；`saturating_add` 只是兜底，避免以后放宽范围时在 debug 构建里 panic。`min(ceiling)` 卡住上限，写回条件用 `>` 而不是 `!=`，所以上限低于当前 CA 时不会把 CA 调低。

## 必要性

写回和读取分开：

- `squad` 只负责沿指针找到名单里的球员；
- `players` 负责读取字段和计算年龄；
- `boost` 只负责年龄档位、CA/PA 上限和写回；
- 以后调整年龄档位或增加别的成长规则时，不用改球队和名单的读取逻辑。
