"""增长规则：按年龄档位和 PA 比例计算下一个月要加的 CA。

规则只在 Python 里实现一份；桥只提供 `players` 和 `write_ca`，不计算年龄档，
也不决定哪些球员要加 CA。

CA 上限只按年龄分档，百分比固定，用整数除法 `potential * percent // 100`
截断：

| 年龄（默认档） | CA 上限 |
| --- | --- |
| `age <= seventy_age`，默认 18.0 | PA 的 70% |
| `seventy_age < age <= eighty_age`，默认到 20.0 | PA 的 80% |
| `eighty_age < age <= ninety_age`，默认到 22.0 | PA 的 90% |
| `ninety_age < age <= growth_age`，默认到 24.0 | PA |
| `age > growth_age` | 不修改 |

`age` 由 Rust 在读取球员时按出生日期和游戏日期算好，单位是十分之一年，截断
到一位小数。Python 直接和四个整岁上限比较：默认档下 18.0 岁仍是 70%，18.1
岁进入 80%；22.4 岁进入 PA 档，24.1 岁直接跳过。

年龄档比例之后再用预期 PA（EPA）封顶：

| 量 | 计算 |
| --- | --- |
| 剩余月数 | 到 `growth_age` 的月数，最多看 36 个月 |
| EPA | `min(PA, CA + delta * 剩余月数)` |
| 最终上限 | `min(年龄档比例 * PA, EPA)` |

剩余月数超过 3 年时只按 3 年算：再远的 PA 在短时间内兑现不了，按远期目标
放行没有意义。剩余时间不足 3 年时 EPA 就是按当前速度能走到的终点，老将因此
不会一直被加到 PA；到达 `growth_age` 时剩余月数为 0，EPA 直接等于当前 CA。

另外用 ECA 表示一年后的预期 CA，只用于展示：

| 量 | 计算 |
| --- | --- |
| ECA | `max(CA, min(CA + delta * min(剩余月数, 12), 最终上限))` |

不足一年可练时按实际剩余月数增加，所以越接近 `growth_age` 加成越小；到达
`growth_age` 时 ECA 等于 CA。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .records import CaChange, Player

ABILITY_MIN = 1
ABILITY_MAX = 200
AGE_MIN = 1
AGE_MAX = 100

DEFAULT_DELTA = 1

# EPA 最多向前看 3 年：再远的 PA 无法在短时间内兑现。
HORIZON_MONTHS = 36


@dataclass(frozen=True)
class AbilityAges:
    """四个年龄档位；百分比固定，超过 `growth_age` 的球员不改。

    Attributes:
        growth_age: 最高可增长年龄，这一档允许 PA 的 100%。
        ninety_age: 这一档及以下允许 PA 的 90%。
        eighty_age: 这一档及以下允许 PA 的 80%。
        seventy_age: 这一档及以下允许 PA 的 70%。
    """

    growth_age: int
    ninety_age: int
    eighty_age: int
    seventy_age: int

    def ceiling(self, age: int, potential: int) -> int | None:
        """返回这个年龄的 CA 上限。

        Args:
            age: 年龄，单位十分之一年。
            potential: 球员的 PA。

        Returns:
            PA 按 70%、80%、90% 或 100% 截断后的上限；超过 `growth_age`
            时返回 `None`，表示不修改。
        """
        if age <= self.seventy_age * 10:
            percent = 70
        elif age <= self.eighty_age * 10:
            percent = 80
        elif age <= self.ninety_age * 10:
            percent = 90
        elif age <= self.growth_age * 10:
            percent = 100
        else:
            return None
        return potential * percent // 100

    def months_left(self, age: int) -> int:
        """返回到 `growth_age` 的剩余月数，最多 `HORIZON_MONTHS`。

        Args:
            age: 年龄，单位十分之一年。

        Returns:
            到达或超过 `growth_age` 时返回 0；其余为剩余月数，最多 36 个月。
            `age` 的十分之一年按 1.2 个月折算后向下取整，所以最小也是 1。
        """
        if age >= self.growth_age * 10:
            return 0
        months = (self.growth_age * 10 - age) * 12 // 10
        return min(months, HORIZON_MONTHS)

    def expected_pa(self, age: int, current: int, potential: int, delta: int) -> int:
        """返回预期 PA：按当前速度和剩余时间能走到的 CA。

        Args:
            age: 年龄，单位十分之一年。
            current: 当前 CA。
            potential: 球员的 PA。
            delta: 每月增加的 CA。

        Returns:
            `min(potential, current + delta * months_left(age))`；到达或超过
            `growth_age` 时没有剩余时间，直接返回当前 `current`。
        """
        if age >= self.growth_age * 10:
            return current
        return min(potential, current + delta * self.months_left(age))

    def expected_ca(self, age: int, current: int, ceiling: int, delta: int) -> int:
        """返回一年后的预期 CA（ECA）。

        剩余不足一年时用实际剩余月数计算，所以年龄越大加成越小。

        Args:
            age: 年龄，单位十分之一年。
            current: 当前 CA。
            ceiling: 最终上限，由 `ceiling` 和 EPA 取小得到。
            delta: 每月增加的 CA。

        Returns:
            `max(current, min(current + delta * min(months_left(age), 12), ceiling))`。
        """
        months = min(self.months_left(age), 12)
        return max(current, min(current + delta * months, ceiling))


# 默认档：24 岁及以下可以增长，之后按 22/20/18 岁逐级降低比例。
DEFAULT_AGES = AbilityAges(
    growth_age=24,
    ninety_age=22,
    eighty_age=20,
    seventy_age=18,
)


def validate_boost(delta: int, ages: AbilityAges) -> None:
    """校验 `delta` 和四个年龄档。

    Args:
        delta: 每月增加的 CA。
        ages: 四个年龄档。

    Raises:
        ValueError: `delta` 不在 `1..=200`、任一档不在 `1..=100`，或不满足
            `seventy_age <= eighty_age <= ninety_age <= growth_age`。
    """
    if not ABILITY_MIN <= delta <= ABILITY_MAX:
        raise ValueError(f"{delta} is outside {ABILITY_MIN}..={ABILITY_MAX}")
    for value in (
        ages.growth_age,
        ages.ninety_age,
        ages.eighty_age,
        ages.seventy_age,
    ):
        if not AGE_MIN <= value <= AGE_MAX:
            raise ValueError(f"{value} is outside {AGE_MIN}..={AGE_MAX}")
    if not (
        ages.seventy_age <= ages.eighty_age
        and ages.eighty_age <= ages.ninety_age
        and ages.ninety_age <= ages.growth_age
    ):
        raise ValueError(
            "age limits must satisfy seventy <= eighty <= ninety <= growth, got "
            f"{ages.seventy_age}/{ages.eighty_age}/{ages.ninety_age}/{ages.growth_age}"
        )


def eca(
    player: Player,
    delta: int,
    ages: AbilityAges,
) -> int:
    """返回任意球员一年后的预期 CA，不论他是否还会增长。

    这是给阵容表用的整球员入口：先按年龄档和 EPA 算出最终上限，再调用
    `AbilityAges.expected_ca` 的公式。`plan` 已经自己算好上限，直接调方法。

    Args:
        player: 球员。
        delta: 每月增加的 CA。
        ages: 四个年龄档。

    Returns:
        ECA；超过 `growth_age` 时上限为空，直接返回当前 CA。
    """
    ceiling = ages.ceiling(player.age, player.potential_ability)
    if ceiling is None:
        return player.current_ability
    ceiling = min(
        ceiling,
        ages.expected_pa(
            player.age,
            player.current_ability,
            player.potential_ability,
            delta,
        ),
    )
    return ages.expected_ca(player.age, player.current_ability, ceiling, delta)


def plan(
    players: Iterable[Player],
    delta: int,
    ages: AbilityAges,
) -> tuple[CaChange, ...]:
    """计算会改哪些球员、改到多少，不写入。

    顺序是：校验参数、遍历球员、超过 `growth_age` 的跳过、按年龄取 PA 的固定
    比例，再用 EPA 封顶、把 CA 增加 `delta` 且不超过上限、只保留 `new_ca`
    大于当前 CA 的条目。ECA 只用于展示，不影响写入。

    Args:
        players: 桥读出的球员。
        delta: 每月增加的 CA。
        ages: 四个年龄档。

    Returns:
        按输入顺序排列的增长计划；达到上限的球员不会出现。

    Raises:
        ValueError: `delta` 或年龄档不合法，规则同 `validate_boost`。
    """
    validate_boost(delta, ages)

    changes: list[CaChange] = []
    for player in players:
        ceiling = ages.ceiling(player.age, player.potential_ability)
        if ceiling is None:
            continue
        expected_pa = ages.expected_pa(
            player.age,
            player.current_ability,
            player.potential_ability,
            delta,
        )
        ceiling = min(ceiling, expected_pa)
        expected_ca = ages.expected_ca(
            player.age,
            player.current_ability,
            ceiling,
            delta,
        )
        new_ca = min(player.current_ability + delta, ceiling)
        if new_ca > player.current_ability:
            changes.append(
                CaChange(
                    uid=player.uid,
                    name=player.name,
                    address=player.address,
                    kind=player.kind,
                    age=player.age,
                    current_ability=player.current_ability,
                    new_ca=new_ca,
                    potential_ability=player.potential_ability,
                    positions=player.positions,
                    ceiling=ceiling,
                    expected_pa=expected_pa,
                    expected_ca=expected_ca,
                )
            )
    return tuple(changes)
