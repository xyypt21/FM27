"""阵容表：按阵型人数和 ECA 排出每个位置的候选。

阵型是一个位置到人数的映射，所有人数相加必须等于 11。每个位置展开
`2 * 人数 + 2` 行，门将固定 2 行；人数为 0 的位置不出现在表里。

候选来自全部球员，按一年后的预期 CA（ECA）从高到低排列，同 ECA 再按预期
PA（EPA）从高到低。同一球员可以同时出现在多个位置，因为一个能踢多个位置的
球员本来就会覆盖多处。候选不足时剩下的行留白，不向上取用其他位置的球员。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .growth import Ages, forecast
from .records import Player

Formation = tuple[tuple[str, int], ...]

# FM 存储位置评分的固定顺序，和 Rust 端的 `POSITIONS` 一致。
POSITIONS = (
    "gk",
    "sw",
    "dl",
    "dc",
    "dr",
    "dm",
    "ml",
    "mc",
    "mr",
    "aml",
    "amc",
    "amr",
    "st",
    "wbl",
    "wbr",
)

# 默认阵型见 `config.py`。

FORMATION_TOTAL = 11
GK_SLOTS = 2


def validate_formation(formation: Formation) -> None:
    """校验阵型位置、人数和总和。

    Args:
        formation: 位置和人数，位置用 `POSITIONS` 里的小写键。

    Raises:
        ValueError: 位置不认识、重复、人数为负数，或总人数不是 11。
    """
    seen: set[str] = set()
    total = 0
    for position, count in formation:
        if position not in POSITIONS:
            raise ValueError(f"unknown formation position {position!r}")
        if position in seen:
            raise ValueError(f"duplicate formation position {position!r}")
        seen.add(position)
        if count < 0:
            raise ValueError(f"formation count for {position} is negative")
        total += count
    if total != FORMATION_TOTAL:
        raise ValueError(
            f"formation must add up to {FORMATION_TOTAL}, got {total}"
        )


def slots(position: str, count: int) -> int:
    """返回这个位置在阵容表里的候选空位数。

    Args:
        position: 小写位置键。
        count: 阵型里这个位置的人数。

    Returns:
        门将固定 `GK_SLOTS`，其余为 `2 * count + 2`。
    """
    if position == "gk":
        return GK_SLOTS
    return 2 * count + 2


@dataclass(frozen=True)
class LineupRow:
    """阵容表里的一行，对应一个位置空位。

    Attributes:
        position: 小写位置键。
        slot: 这个位置里的第几个空位，从 1 开始。
        name: 球员姓名；空位为 `None`。
        age: 一位小数的年龄；空位为 `None`。
        expected_ca: 一年后的预期 CA（ECA）；空位为 `None`。
        expected_pa: 预期 PA（EPA）；空位为 `None`。
    """

    position: str
    slot: int
    name: str | None
    age: str | None
    expected_ca: int | None
    expected_pa: int | None


def build(
    players: Iterable[Player],
    formation: Formation,
    delta: int,
    ages: Ages,
) -> tuple[LineupRow, ...]:
    """按阵型展开每个位置的空位，并填入排好序的候选。

    Args:
        players: 全部球员。
        formation: 位置和人数，人数为 0 的位置跳过。
        delta: 每月增加的 CA，用于计算 ECA 和 EPA。
        ages: 四个年龄档，用于计算 ECA 和 EPA。

    Returns:
        按阵型顺序排列的空位行；候选不足时后面的行为空。

    Raises:
        ValueError: 阵型不合法，规则同 `validate_formation`。
    """
    validate_formation(formation)
    ranked = []
    for player in players:
        _, expected_pa, expected_ca = forecast(
            player.age,
            player.current_ability,
            player.potential_ability,
            delta,
            ages,
        )
        ranked.append((expected_ca, expected_pa, player))
    ranked.sort(key=lambda item: (-item[0], -item[1], item[2].name))

    rows: list[LineupRow] = []
    for position, count in formation:
        if count == 0:
            continue
        capacity = slots(position, count)
        eligible = [item for item in ranked if position in item[2].positions]
        for slot in range(capacity):
            if slot < len(eligible):
                expected_ca, expected_pa, player = eligible[slot]
                rows.append(
                    LineupRow(
                        position=position,
                        slot=slot + 1,
                        name=player.name,
                        age=player.age_text,
                        expected_ca=expected_ca,
                        expected_pa=expected_pa,
                    )
                )
            else:
                rows.append(LineupRow(position, slot + 1, None, None, None, None))
    return tuple(rows)
