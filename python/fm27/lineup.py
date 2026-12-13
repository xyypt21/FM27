"""阵容表：按阵型人数和 ECA 排出每个位置的候选。

阵型是一个位置到人数的映射，所有人数相加必须等于 11。每个位置展开
`2 * 人数 + 2` 行，门将固定 2 行；人数为 0 的位置不出现在表里。

候选来自全部球员，按一年后的预期 CA（ECA）从高到低排列，同 ECA 再按预期
PA（EPA）从高到低。同一球员可以同时出现在多个位置，因为一个能踢多个位置的
球员本来就会覆盖多处。候选不足时直接跳过，不补空行，也不向上取用其他位置
的球员。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .records import Player

Formation = tuple[tuple[str, int], ...]

# 位置键的固定顺序：页面表单和 `fm27.json` 都按这个顺序输出。顺序只影响显示
# 和序列化；Rust 端按字节位置解析评分，两边的先后不必相同，键名必须一致。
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
    """阵容表里的一行，对应一个有球员的位置空位。

    Attributes:
        position: 小写位置键。
        slot: 这个位置里的第几个空位，从 1 开始。
        name: 球员姓名。
        age: 一位小数的年龄。
        expected_ca: 一年后的预期 CA（ECA）。
        expected_pa: 预期 PA（EPA）。
    """

    position: str
    slot: int
    name: str
    age: str
    expected_ca: int
    expected_pa: int


def build(
    players: Iterable[Player],
    formation: Formation,
) -> tuple[LineupRow, ...]:
    """按阵型填入每个位置排好序的候选。

    Args:
        players: 全部球员，已经过 `growth.rate`，带 ECA 和 EPA。
        formation: 位置和人数，人数为 0 的位置跳过。

    Returns:
        按阵型顺序排列的候选行；候选不足时不补空行。

    Raises:
        ValueError: 阵型不合法，规则同 `validate_formation`。
    """
    validate_formation(formation)
    ranked = sorted(
        players,
        key=lambda player: (
            -player.expected_ca,
            -player.expected_pa,
            player.name,
        ),
    )

    rows: list[LineupRow] = []
    for position, count in formation:
        if count == 0:
            continue
        capacity = slots(position, count)
        eligible = [player for player in ranked if position in player.positions]
        for slot in range(capacity):
            if slot < len(eligible):
                player = eligible[slot]
                rows.append(
                    LineupRow(
                        position=position,
                        slot=slot + 1,
                        name=player.name,
                        age=player.age_text,
                        expected_ca=player.expected_ca,
                        expected_pa=player.expected_pa,
                    )
                )
    return tuple(rows)
