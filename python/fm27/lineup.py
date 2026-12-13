"""阵容表：按阵型人数和 ECA 排出每个位置的候选。

阵型是一个位置到人数的映射，所有人数相加必须等于 11。每个位置列出
`2 * 人数 + 2` 个候选，门将固定 2 个；人数为 0 的位置不出现在表里。

候选来自全部球员，按一年后的预期 CA（ECA）从高到低排列。同一球员可以同时
出现在多个位置，因为一个能踢多个位置的球员本来就会覆盖多处。候选不足时空位
留白，不向上取用其他位置的球员。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .growth import AbilityAges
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

# 默认阵型：3 DC、1 DL、1 DR、2 MC、1 AML、1 AMR、1 ST、1 GK，共 11 人。
DEFAULT_FORMATION: Formation = (
    ("gk", 1),
    ("sw", 0),
    ("dl", 1),
    ("dc", 3),
    ("dr", 1),
    ("dm", 0),
    ("ml", 0),
    ("mc", 2),
    ("mr", 0),
    ("aml", 1),
    ("amc", 0),
    ("amr", 1),
    ("st", 1),
    ("wbl", 0),
    ("wbr", 0),
)

FORMATION_TOTAL = 11
GK_SLOTS = 2


def validate_formation(formation: Formation) -> None:
    """校验阵型位置、人数和总和。

    Args:
        formation: 位置和人数，位置用 `POSITIONS` 里的小写键。

    Raises:
        ValueError: 位置不认识、重复、人数不是 `0..=11`，或总人数不是 11。
    """
    seen: set[str] = set()
    total = 0
    for position, count in formation:
        if position not in POSITIONS:
            raise ValueError(f"unknown formation position {position!r}")
        if position in seen:
            raise ValueError(f"duplicate formation position {position!r}")
        seen.add(position)
        if not 0 <= count <= FORMATION_TOTAL:
            raise ValueError(
                f"formation count for {position} is outside 0..={FORMATION_TOTAL}"
            )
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
class LineupPlayer:
    """阵容表里的一名候选；只保留展示需要的字段。

    Attributes:
        name: 球员姓名。
        age: 一位小数的年龄。
        current_ability: 当前 CA。
        expected_ca: 一年后的预期 CA（ECA）。
        potential_ability: 潜在能力 PA。
    """

    name: str
    age: str
    current_ability: int
    expected_ca: int
    potential_ability: int


@dataclass(frozen=True)
class PositionLine:
    """阵容表里的一行位置。

    Attributes:
        position: 小写位置键。
        count: 阵型里这个位置的人数。
        capacity: 候选空位数。
        players: 按 ECA 排好的候选，最多 `capacity` 人。
    """

    position: str
    count: int
    capacity: int
    players: tuple[LineupPlayer, ...]


def _eca(player: Player, delta: int, ages: AbilityAges) -> int:
    """返回球员的 ECA；超过 `growth_age` 时就是当前 CA。"""
    forecast = ages.forecast(
        player.age,
        player.current_ability,
        player.potential_ability,
        delta,
    )
    return player.current_ability if forecast is None else forecast.expected_ca


def build(
    players: Iterable[Player],
    formation: Formation,
    delta: int,
    ages: AbilityAges,
) -> tuple[PositionLine, ...]:
    """按阵型和 ECA 填充每个位置的候选。

    Args:
        players: 全部球员。
        formation: 位置和人数，人数为 0 的位置跳过。
        delta: 每月增加的 CA，用于计算 ECA。
        ages: 四个年龄档，用于计算 ECA。

    Returns:
        按阵型顺序排列的位置行；候选不足时空位不补。

    Raises:
        ValueError: 阵型不合法，规则同 `validate_formation`。
    """
    validate_formation(formation)
    ranked = sorted(
        players,
        key=lambda player: (
            -_eca(player, delta, ages),
            -player.current_ability,
            player.name,
        ),
    )

    lines: list[PositionLine] = []
    for position, count in formation:
        if count == 0:
            continue
        capacity = slots(position, count)
        eligible = [player for player in ranked if position in player.positions]
        chosen = tuple(
            LineupPlayer(
                name=player.name,
                age=player.age_text,
                current_ability=player.current_ability,
                expected_ca=_eca(player, delta, ages),
                potential_ability=player.potential_ability,
            )
            for player in eligible[:capacity]
        )
        lines.append(
            PositionLine(
                position=position,
                count=count,
                capacity=capacity,
                players=chosen,
            )
        )
    return tuple(lines)
