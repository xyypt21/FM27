"""阵容表：按阵型人数和 ECA 排出每个位置的候选。

阵型是一个位置到人数的映射，所有人数相加必须等于 11。每个位置展开
`2 * 人数 + 2` 行，门将固定 2 行；人数为 0 的位置不出现在表里。

候选来自全部球员，按一年后的预期 CA（ECA）从高到低排列，同 ECA 再按预期
PA（EPA）从高到低。同一球员可以同时出现在多个位置，因为一个能踢多个位置的
球员本来就会覆盖多处。候选不足时直接跳过，不补空行，也不向上取用其他位置
的球员。

`buy` 再从阵容表给出补强顺序：取所有行 ECA 最低的约 20% 作为阈值，低于阈值
的球员按 `阈值 - ECA + 1` 计入所在位置，分数越高越需要补强。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .config import Formation, validate_formation
from .records import Player

GK_SLOTS = 2

# Buy 阈值取 ECA 最低的约 20%。
BUY_BOTTOM_PERCENT = 20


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


@dataclass(frozen=True)
class BuyRow:
    """Buy 表里的一行。

    Attributes:
        position: 小写位置键。
        score: 低于阈值的球员缺口之和，越大越需要补强。
    """

    position: str
    score: int


def buy(rows: Iterable[LineupRow]) -> tuple[int | None, tuple[BuyRow, ...]]:
    """按阵容表的 ECA 分布给出各位置的补强顺序。

    阈值取 ECA 最低的约 20%：把 ECA 从小到大排列，取第
    `len(rows) * BUY_BOTTOM_PERCENT // 100` 个值，至少取一个。ECA 严格小于
    阈值的行按 `阈值 - ECA + 1` 计入所在位置，再按分数从高到低排列；同分
    保持阵容表里的位置顺序。

    Args:
        rows: `build` 返回的阵容表行。

    Returns:
        `(阈值, 位置行)`；没有阵容行时阈值是 `None`，位置行是空元组。
    """
    rows = tuple(rows)
    if not rows:
        return None, ()
    ecas = sorted(row.expected_ca for row in rows)
    bottom = len(ecas) * BUY_BOTTOM_PERCENT // 100
    # 至少留一行低于阈值；只有一行时再用 min 收回合法下标。
    index = min(len(ecas) - 1, max(1, bottom))
    threshold = ecas[index]
    scores: dict[str, int] = {}
    for row in rows:
        scores.setdefault(row.position, 0)
        if row.expected_ca < threshold:
            scores[row.position] += threshold - row.expected_ca + 1
    ranked = sorted(scores.items(), key=lambda item: -item[1])
    return threshold, tuple(
        BuyRow(position, score) for position, score in ranked
    )
