"""增长规则：按年龄档位和 PA 比例计算下一个月要加的 CA。

规则从 Rust 的 `boost.rs` 搬到这里；读名单和写 CA 仍由桥完成。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .model import Change, Player

ABILITY_MIN = 1
ABILITY_MAX = 200
AGE_MIN = 1
AGE_MAX = 100

DEFAULT_DELTA = 1


@dataclass(frozen=True)
class AbilityAges:
    """四个年龄档位；百分比固定，超过 `growth_age` 的球员不改。"""

    growth_age: int
    ninety_age: int
    eighty_age: int
    seventy_age: int

    def ceiling(self, age: int, potential: int) -> int | None:
        """返回这个年龄的 CA 上限；`age` 是十分之一年，超过 `growth_age` 返回 `None`。"""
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


DEFAULT_AGES = AbilityAges(
    growth_age=24,
    ninety_age=22,
    eighty_age=20,
    seventy_age=18,
)


def validate_boost(delta: int, ages: AbilityAges) -> None:
    """校验 `delta` 和四个年龄档。"""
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


def plan(
    players: Iterable[Player],
    delta: int,
    ages: AbilityAges,
) -> tuple[Change, ...]:
    """计算会改哪些球员、改到多少，不写入；达到上限的球员不会出现。"""
    validate_boost(delta, ages)

    changes: list[Change] = []
    for player in players:
        ceiling = ages.ceiling(player.age, player.potential_ability)
        if ceiling is None:
            continue
        new_ca = min(player.current_ability + delta, ceiling)
        if new_ca > player.current_ability:
            changes.append(
                Change(
                    uid=player.uid,
                    name=player.name,
                    address=player.address,
                    kind=player.kind,
                    age=player.age,
                    current_ability=player.current_ability,
                    new_ca=new_ca,
                    potential_ability=player.potential_ability,
                    ceiling=ceiling,
                )
            )
    return tuple(changes)
