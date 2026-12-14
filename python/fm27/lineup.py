"""阵容表：按阵型人数和 ECA 排出每个位置的候选。

阵型是一个位置到人数的映射，所有人数相加必须等于 11。每个位置展开
`2 * 人数 + 2` 行，门将固定 2 行；人数为 0 的位置不出现在表里。

候选来自全部球员，租出的球员除外，按一年后的预期 CA（ECA）从高到低排列，
同 ECA 再按预期 PA（EPA）从高到低。每个位置留最后一个空位给 EPA 外卡：先按 ECA 填满其余
空位，再选该位置剩余球员里 EPA 最高的一个，已经选过的不重复。这样低 ECA、
高 EPA 的球员也能出现在阵容表里。同一球员可以同时出现在多个位置，因为一个
能踢多个位置的球员本来就会覆盖多处。候选不足时直接跳过，不补空行，也不向上
取用其他位置的球员。

`buy` 再从阵容表给出补强顺序：取所有行 EPA 最低的约 20% 作为阈值，不高于
阈值的球员按 `阈值 - EPA` 计入所在位置，分数越高越需要补强。

`sell` 给出出售候选：不在阵容表里，并且年龄到了 `growth_age`，或者年龄到了
`ninety_age` 且 EPA 低于 Buy 阈值；按年龄从大到小排列。
"""

from __future__ import annotations

from collections.abc import Iterable
from dataclasses import dataclass

from .config import Formation, validate_formation
from .growth import Ages
from .records import Player

GK_SLOTS = 2

# Buy 阈值取 EPA 最低的约 20%。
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
        uid: 球员 UID，用来判断球员是否已经在阵容表里。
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
    uid: int = 0


def build(
    players: Iterable[Player],
    formation: Formation,
) -> tuple[LineupRow, ...]:
    """按阵型填入每个位置排好序的候选。

    Args:
        players: 全部球员，已经过 `growth.rate`，带 ECA 和 EPA；租出的球员不进入阵容表。
        formation: 位置和人数，人数为 0 的位置跳过。

    Returns:
        按阵型顺序排列的候选行。每个位置先用 ECA 填前面的空位，最后一个
        空位填 EPA 外卡；候选不足时不补空行。

    Raises:
        ValueError: 阵型不合法，规则同 `validate_formation`。
    """
    validate_formation(formation)
    ranked = sorted(
        (player for player in players if player.loan != "out"),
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
        selected = eligible[: capacity - 1]
        if len(eligible) > len(selected):
            chosen = {player.uid for player in selected}
            wildcard = next(
                player
                for player in sorted(
                    eligible,
                    key=lambda player: (
                        -player.expected_pa,
                        -player.expected_ca,
                        player.name,
                    ),
                )
                if player.uid not in chosen
            )
            selected.append(wildcard)
        for slot, player in enumerate(selected, start=1):
            rows.append(
                LineupRow(
                    position=position,
                    slot=slot,
                    name=player.name,
                    age=player.age_text,
                    expected_ca=player.expected_ca,
                    expected_pa=player.expected_pa,
                    uid=player.uid,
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

    阈值取 EPA 最低的约 20%：把 EPA 从小到大排列，取第
    `len(rows) * BUY_BOTTOM_PERCENT // 100` 个值。EPA 小于阈值的行按
    `阈值 - EPA` 计入所在位置，再按分数从高到低排列；同分保持阵容表里
    的位置顺序，分数为 0 的位置不返回。

    Args:
        rows: `build` 返回的阵容表行。

    Returns:
        `(阈值, 位置行)`；没有阵容行时阈值是 `None`，位置行是空元组。
    """
    rows = tuple(rows)
    if not rows:
        return None, ()
    epas = sorted(row.expected_pa for row in rows)
    threshold = epas[len(epas) * BUY_BOTTOM_PERCENT // 100]
    scores: dict[str, int] = {}
    for row in rows:
        scores.setdefault(row.position, 0)
        if row.expected_pa < threshold:
            scores[row.position] += threshold - row.expected_pa
    ranked = sorted(
        ((position, score) for position, score in scores.items() if score),
        key=lambda item: -item[1],
    )
    return threshold, tuple(
        BuyRow(position, score) for position, score in ranked
    )


@dataclass(frozen=True)
class SellRow:
    """Sell 表里的一行。

    Attributes:
        name: 球员姓名。
        age: 一位小数的年龄。
        positions: 能踢的位置。
        expected_ca: 一年后的预期 CA（ECA）。
        expected_pa: 预期 PA（EPA）。
    """

    name: str
    age: str
    positions: tuple[str, ...]
    expected_ca: int
    expected_pa: int


def sell(
    players: Iterable[Player],
    rows: Iterable[LineupRow],
    ages: Ages,
    threshold: int | None,
) -> tuple[SellRow, ...]:
    """列出不在阵容表里、可以考虑出售的球员。

    条件是年龄达到 `growth_age`，或者年龄达到 `ninety_age` 且 EPA 低于
    `threshold`；租出的球员不列出。结果按年龄从大到小排列，同年龄按姓名排列。

    Args:
        players: 全部球员，已经过 `growth.rate`。
        rows: `build` 返回的阵容表行。
        ages: `(growth_age, ninety_age, eighty_age, seventy_age)`。
        threshold: `buy` 返回的 EPA 阈值；没有阵容行时为 `None`。

    Returns:
        出售候选行；没有候选时是空元组。
    """
    rows = tuple(rows)
    listed = {row.uid for row in rows}
    growth_age, ninety_age, _, _ = ages
    candidates = [
        player
        for player in players
        if player.loan != "out"
        and player.uid not in listed
        and (
            player.age >= growth_age * 10
            or (
                player.age >= ninety_age * 10
                and threshold is not None
                and player.expected_pa < threshold
            )
        )
    ]
    candidates.sort(key=lambda player: (-player.age, player.name))
    return tuple(
        SellRow(
            name=player.name,
            age=player.age_text,
            positions=player.positions,
            expected_ca=player.expected_ca,
            expected_pa=player.expected_pa,
        )
        for player in candidates
    )
