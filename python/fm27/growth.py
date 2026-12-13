"""增长规则：按年龄档位和 PA 比例计算每月增加的 CA。

规则只在 Python 里实现一份；桥只提供 `players` 和 `write_ca`，不计算年龄档，
也不决定哪些球员要加 CA。年龄档是一个四元组，顺序固定为
`(growth_age, ninety_age, eighty_age, seventy_age)`，默认值见 `config.py`。

CA 上限先按年龄分档，百分比固定，用整数除法 `potential * percent // 100`
截断：

| 年龄（默认档） | 年龄档上限 |
| --- | --- |
| `age < seventy_age`，默认 18.0 | PA 的 70% |
| `seventy_age <= age < eighty_age`，默认到 20.0 | PA 的 80% |
| `eighty_age <= age < ninety_age`，默认到 22.0 | PA 的 90% |
| `ninety_age <= age < growth_age`，默认到 24.0 | PA |
| `age >= growth_age` | 不修改 |

`age` 由 Rust 在读取球员时按出生日期和游戏日期算好，单位是十分之一年，截断
到一位小数。Python 直接和四个整岁上限比较：默认档下 17.9 岁仍是 70%，18.0
岁进入 80%；21.9 岁仍是 90%，22.0 岁进入 PA 档；24.0 岁直接跳过。到达
`growth_age` 时剩余月数为 0，`forecast` 返回 `(CA, CA, CA)`。

年龄档上限之后再用预期 PA（EPA）封顶：

| 量 | 计算 |
| --- | --- |
| 剩余月数 | 到 `growth_age` 的月数，最多看 `EPA_HORIZON_YEARS` 年 |
| EPA | `min(PA, CA + delta * 剩余月数)` |
| 最终上限 | `min(年龄档上限, EPA)` |

剩余月数超过 3 年时只按 3 年算：再远的 PA 在短时间内兑现不了，按远期目标
放行没有意义。剩余时间不足 3 年时 EPA 就是按当前速度能走到的终点，老将因此
不会一直被加到 PA；到达 `growth_age` 时剩余月数为 0，EPA 直接等于当前 CA。

另外用 ECA 表示一年后的预期 CA，只用于展示：

| 量 | 计算 |
| --- | --- |
| ECA | `max(CA, min(CA + delta * min(剩余月数, ECA_WINDOW_YEARS * 12), 最终上限))` |

不足一年可练时按实际剩余月数增加，所以越接近 `growth_age` 加成越小；到达
`growth_age` 时 ECA 等于 CA。

年龄档上限、EPA 和 ECA 由 `forecast` 一次算出；`rate` 读取球员后为每人填一次，
`plan` 和阵容表都直接读 `Player` 上的这些字段，不再重复计算。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import replace

from .records import CaChange, Player

ABILITY_MIN = 1
ABILITY_MAX = 200
AGE_MIN = 1
AGE_MAX = 100

# EPA 最多向前看 3 年：再远的 PA 无法在短时间内兑现。
EPA_HORIZON_YEARS = 3

# ECA 表示一年后的预期 CA。
ECA_WINDOW_YEARS = 1

# 年龄档元组的字段顺序：(growth_age, ninety_age, eighty_age, seventy_age)。
Ages = tuple[int, int, int, int]


def forecast(
    age: int,
    current: int,
    potential: int,
    delta: int,
    ages: Ages,
) -> tuple[int, int, int]:
    """一次算出最终上限、EPA 和 ECA。

    剩余月数只算一次，年龄档上限、EPA 和 ECA 共用同一份中间结果。

    Args:
        age: 年龄，单位十分之一年。
        current: 当前 CA。
        potential: 球员的 PA。
        delta: 每月增加的 CA。
        ages: 四个年龄档，顺序见模块说明。

    Returns:
        `(ceiling, expected_pa, expected_ca)`；`ceiling` 已经和 EPA 取小。
        到达或超过 `growth_age` 时三个值都等于当前 CA，表示不修改。
    """
    growth_age, ninety_age, eighty_age, seventy_age = ages
    if age < seventy_age * 10:
        percent = 70
    elif age < eighty_age * 10:
        percent = 80
    elif age < ninety_age * 10:
        percent = 90
    elif age < growth_age * 10:
        percent = 100
    else:
        return current, current, current

    months = (growth_age * 10 - age) * 12 // 10
    months = min(months, EPA_HORIZON_YEARS * 12)
    expected_pa = min(potential, current + delta * months)
    ceiling = min(potential * percent // 100, expected_pa)
    expected_ca = max(
        current,
        min(current + delta * min(months, ECA_WINDOW_YEARS * 12), ceiling),
    )
    return ceiling, expected_pa, expected_ca


def validate_boost(delta: int, ages: Ages) -> None:
    """校验 `delta` 和四个年龄档。

    Args:
        delta: 每月增加的 CA。
        ages: 四个年龄档，顺序见模块说明。

    Raises:
        ValueError: `delta` 不在 `1..=200`、年龄档不是四个值、任一档不在
            `1..=100`，或不满足 `seventy_age <= eighty_age <= ninety_age <= growth_age`。
    """
    if len(ages) != 4:
        raise ValueError(f"ages must have four values, got {len(ages)}")
    growth_age, ninety_age, eighty_age, seventy_age = ages
    if not ABILITY_MIN <= delta <= ABILITY_MAX:
        raise ValueError(f"{delta} is outside {ABILITY_MIN}..={ABILITY_MAX}")
    for value in (growth_age, ninety_age, eighty_age, seventy_age):
        if not AGE_MIN <= value <= AGE_MAX:
            raise ValueError(f"{value} is outside {AGE_MIN}..={AGE_MAX}")
    if not seventy_age <= eighty_age <= ninety_age <= growth_age:
        raise ValueError(
            "age limits must satisfy seventy <= eighty <= ninety <= growth, got "
            f"{seventy_age}/{eighty_age}/{ninety_age}/{growth_age}"
        )


def rate(
    players: Iterable[Player],
    delta: int,
    ages: Ages,
) -> tuple[Player, ...]:
    """读取球员后按当前参数补上上限、EPA 和 ECA。

    每名球员只调用一次 `forecast`；后续的 `plan` 和阵容表直接读 `Player`
    上的字段，不再重复计算。

    Args:
        players: 桥读出的球员。
        delta: 每月增加的 CA。
        ages: 四个年龄档，顺序见模块说明。

    Returns:
        带 `ceiling`、`expected_pa` 和 `expected_ca` 的球员，顺序不变。

    Raises:
        ValueError: `delta` 或年龄档不合法，规则同 `validate_boost`。
    """
    validate_boost(delta, ages)
    rated: list[Player] = []
    for player in players:
        ceiling, expected_pa, expected_ca = forecast(
            player.age,
            player.current_ability,
            player.potential_ability,
            delta,
            ages,
        )
        rated.append(
            replace(
                player,
                ceiling=ceiling,
                expected_pa=expected_pa,
                expected_ca=expected_ca,
            )
        )
    return tuple(rated)


def plan(
    players: Iterable[Player],
    delta: int,
) -> tuple[CaChange, ...]:
    """计算会改哪些球员、改到多少，不写入。

    输入应经过 `rate`，每名球员的 `ceiling` 已经算好。把 CA 增加 `delta` 且
    不超过上限，只保留 `new_ca` 大于当前 CA 的条目；到达或超过 `growth_age`
    时上限等于当前 CA，因此不会产生改动。

    Args:
        players: 已经过 `rate` 的球员。
        delta: 每月增加的 CA。

    Returns:
        按输入顺序排列的增长计划；达到上限的球员不会出现。
    """
    changes: list[CaChange] = []
    for player in players:
        new_ca = min(player.current_ability + delta, player.ceiling)
        if new_ca > player.current_ability:
            changes.append(CaChange(**vars(player), new_ca=new_ca))
    return tuple(changes)
