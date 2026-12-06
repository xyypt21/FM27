"""ACA 与 APA、阵型的深度配额、哪些球员填补配额，以及出售规则允许卖掉谁。"""

from __future__ import annotations

import math
from dataclasses import dataclass, field

from fm27.date import _f32
from fm27.settings import GrowthSettings, _number, _round_half_up, growth_cap

#: 阵型可以使用的位置键，与游戏保存的写法一致；窗口和设置文本使用大写。
POSITIONS = ("GK", "SW", "DL", "DC", "DR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST", "WBL", "WBR")

#: 入选球员 APA 的底部比例；低于该分位视为该位置深度不足。
WEAK_APA_SHARE = 0.2

#: 门将需要一名替补；其他每个位置按每名首发两名球员再加两名计算。
GOALKEEPER_DEPTH = 2


@dataclass
class Candidate:
    """游戏读出的球员，尚未计算 ACA 和 APA。"""

    uid: int
    name: str
    #: 年龄（年 + 十分之一年）；出生日期或游戏日期未知时为 `None`。
    age: float | None
    ca: int
    pa: int
    #: 他能踢的位置，大小写不限；比较时统一转为大写。
    positions: list[str]
    loaned_out: bool = False
    transfer_listed: bool = False


@dataclass
class SquadEntry:
    """已计算好 ACA 和 APA 的候选球员。"""

    uid: int
    name: str
    age: float | None
    ca: int
    pa: int
    positions: list[str]
    loaned_out: bool
    transfer_listed: bool
    aca: int
    apa: int


@dataclass
class PositionLine:
    """阵型中的一个位置：配额、填补该位置的球员，以及缺失情况。"""

    position: str
    quota: int
    #: 放在该位置的球员，按 ACA 从高到低。
    chosen: list[SquadEntry] = field(default_factory=list)
    #: `chosen` 中有多少球员处于阵容 APA 的底部区间。
    weak: int = 0
    #: 高于底线、能踢该位置的剩余球员；每名弱球员最多一名替补。
    covers: list[SquadEntry] = field(default_factory=list)
    #: 仍没有替补的弱球员数量。
    missing: int = 0
    #: 这些未覆盖弱球员低于底线的程度：每人 `floor − APA + 1`，求和。
    gap_score: int = 0

    def count(self) -> int:
        return len(self.chosen)

    def highest_apa(self) -> int | None:
        return max((player.apa for player in self.chosen), default=None)

    def weakest_apa(self) -> int | None:
        return min((player.apa for player in self.chosen), default=None)

    def weakest_aca(self) -> int | None:
        return self.chosen[-1].aca if self.chosen else None

    def status(self) -> str:
        """窗口显示的状态：`not used`、`empty`、`NEEDS DEPTH xN`、`covered by …`、`N short` 或 `ok`。"""
        if self.quota == 0:
            return "not used"
        if not self.chosen:
            return "empty"
        if self.missing > 0:
            return f"NEEDS DEPTH x{self.missing}"
        if self.weak > 0 and self.covers:
            return f"covered by {_cover_text(self.covers)}"
        if self.count() < self.quota:
            return f"{self.quota - self.count()} short"
        return "ok"


@dataclass
class Sale:
    player: SquadEntry
    reason: str


@dataclass
class FilledSquad:
    #: 每个位置的深度配额，按游戏中的顺序；阵型未使用的位置配额为 0。
    depth: list[tuple[str, int]]
    floor: int | None
    positions: list[PositionLine]
    #: 没有填入任何配额的球员，按 ACA 从高到低。
    unused: list[SquadEntry]
    loaned_out: list[SquadEntry]
    sell: list[Sale]
    #: 至少填补了一个位置的不同球员数量。
    unique: int


def _round_float(value: float) -> int:
    return _round_half_up(value)


def ca_after_years(ca: int, years: float, monthly_gain: int) -> int:
    """球员经过 `years` 年每月增长后的 CA，四舍五入为整数。"""
    years = _f32(years)
    return _round_float(float(ca) + float(monthly_gain) * 12.0 * years)


def predict_apa(ca: int, pa: int, age: float | None, settings: GrowthSettings) -> int:
    """把 CA 预测到 `max_age`，同时受 PA 和 `apa_shortfall_years` 限制：较短的那个预测生效。"""
    if age is None:
        return ca
    age = _f32(age)
    max_age = _f32(float(settings.max_age))
    if age >= max_age:
        return ca
    to_max_age = ca_after_years(ca, _f32(max_age - age), settings.monthly_gain)
    within_limit = ca_after_years(ca, _f32(settings.apa_shortfall_years), settings.monthly_gain)
    return min(pa, to_max_age, within_limit)


def predict_aca(ca: int, pa: int, age: float | None, settings: GrowthSettings) -> int:
    """CA 加上 `aca_growth_years` 年的增长，同时受年龄上限和 APA 限制。"""
    if age is None:
        return ca
    age = _f32(age)
    if age >= _f32(float(settings.max_age)):
        return ca
    cap = growth_cap(float(age), pa, settings.cap)
    after_growth = ca_after_years(ca, _f32(settings.aca_growth_years), settings.monthly_gain)
    return max(ca, min(after_growth, cap, predict_apa(ca, pa, age, settings)))


def prepare(candidates: list[Candidate], settings: GrowthSettings) -> list[SquadEntry]:
    """为每名候选球员计算 ACA 和 APA，先按 ACA 从高到低，再按 APA 从高到低排序。"""
    entries = [
        SquadEntry(
            uid=candidate.uid,
            name=candidate.name,
            age=candidate.age,
            ca=candidate.ca,
            pa=candidate.pa,
            positions=[position.upper() for position in candidate.positions],
            loaned_out=candidate.loaned_out,
            transfer_listed=candidate.transfer_listed,
            aca=predict_aca(candidate.ca, candidate.pa, candidate.age, settings),
            apa=predict_apa(candidate.ca, candidate.pa, candidate.age, settings),
        )
        for candidate in candidates
    ]
    entries.sort(key=lambda entry: (-entry.aca, -entry.apa, entry.uid))
    return entries


def parse_formation(text: str) -> list[tuple[str, int]]:
    """解析阵型文本：逗号、分号或换行分隔的 `POSITION COUNT` 对。数量可以为 0。"""
    formation: list[tuple[str, int]] = []
    for chunk in text.replace(";", ",").replace("\n", ",").split(","):
        chunk = chunk.strip()
        if not chunk:
            continue
        if "=" in chunk:
            key, count = chunk.split("=", 1)
        else:
            parts = chunk.split()
            if len(parts) != 2:
                raise ValueError(f"write each position as `GK 1`, not `{chunk}`")
            key, count = parts
        key = key.strip().upper()
        if key not in POSITIONS:
            raise ValueError(f"unknown position `{key}`")
        if any(seen == key for seen, _ in formation):
            raise ValueError(f"`{key}` is named twice")
        try:
            number = int(count.strip())
        except ValueError:
            raise ValueError(f"`{chunk}` needs a whole number of starters") from None
        if not 0 <= number <= 255:
            raise ValueError(f"`{chunk}` needs a whole number of starters")
        formation.append((key, number))
    if not formation:
        raise ValueError("the formation is empty")
    return formation


def position_counts(formation: list[tuple[str, int]]) -> list[tuple[str, int]]:
    """按游戏顺序返回每个位置的首发人数；文本未列出的位置为 0。"""
    return [(position, dict(formation).get(position, 0)) for position in POSITIONS]


def counts_from_map(counts) -> list[tuple[str, int]]:
    """把位置/人数对转换为全部 15 个位置的有序计数；未知位置或合计不是 11 时抛错。"""
    ordered = dict(position_counts([]))
    for key, count in counts:
        key = key.strip().upper()
        if key not in ordered:
            raise ValueError(f"unknown position `{key}`")
        ordered[key] = count
    starters = sum(ordered.values())
    if starters != 11:
        raise ValueError(f"the starters must add up to 11, not {starters}")
    return [(position, ordered[position]) for position in POSITIONS]


def formation_text(counts: list[tuple[str, int]]) -> str:
    """按游戏顺序把计数写成阵型文本，省略首发人数为 0 的位置。"""
    return ", ".join(f"{position} {count}" for position, count in counts if count > 0)


def depth_quotas(formation: list[tuple[str, int]]) -> list[tuple[str, int]]:
    """按游戏顺序返回每个位置的深度配额；没有首发的位置配额为 0。"""
    starters = sum(count for _, count in formation)
    if starters != 11:
        raise ValueError(f"the formation must have 11 starters, not {starters}")
    counts = dict(formation)
    quotas = []
    for position in POSITIONS:
        count = counts.get(position, 0)
        if count == 0:
            quota = 0
        elif position == "GK":
            quota = GOALKEEPER_DEPTH
        else:
            quota = count * 2 + 2
        quotas.append((position, quota))
    return quotas


def build_squad(candidates: list[Candidate], settings: GrowthSettings) -> FilledSquad:
    """计算完整报告：阵型、阵容、底线、缺口和出售候选。"""
    settings.validate()
    formation = parse_formation(settings.formation)
    depth = depth_quotas(formation)
    entries = prepare(candidates, settings)

    loaned_out = [entry for entry in entries if entry.loaned_out]
    available = [entry for entry in entries if not entry.loaned_out]
    filled, unused = _fill_squad(available, depth)

    members = [player for group in filled for player in group]
    floor = _apa_floor([player.apa for player in members])
    positions: list[PositionLine] = []
    for (position, quota), chosen in zip(depth, filled):
        if not chosen:
            positions.append(PositionLine(position=position, quota=quota))
            continue
        weak_apas = [player.apa for player in chosen if floor is not None and player.apa <= floor]
        weak = len(weak_apas)
        covers = _internal_cover(position, unused, floor, weak)
        missing = max(0, weak - len(covers))
        gap = _gap_score(floor if floor is not None else 0, weak_apas, missing)
        positions.append(
            PositionLine(
                position=position,
                quota=quota,
                chosen=chosen,
                weak=weak,
                covers=covers,
                missing=missing,
                gap_score=gap,
            )
        )

    unique = len({player.uid for player in members})
    sell = _sell_candidates(unused, floor, settings)
    sell.sort(key=lambda sale: -(sale.player.age if sale.player.age is not None else 0.0))

    return FilledSquad(
        depth=depth,
        floor=floor,
        positions=positions,
        unused=unused,
        loaned_out=loaned_out,
        sell=sell,
        unique=unique,
    )


def _fill_squad(
    entries: list[SquadEntry], depth: list[tuple[str, int]]
) -> tuple[list[list[SquadEntry]], list[SquadEntry]]:
    filled: list[list[SquadEntry]] = [[] for _ in depth]
    unused: list[SquadEntry] = []
    for entry in entries:
        placed = False
        for index, (position, quota) in enumerate(depth):
            if position not in entry.positions or len(filled[index]) >= quota:
                continue
            filled[index].append(entry)
            placed = True
        if not placed:
            unused.append(entry)
    return filled, unused


def _apa_floor(values) -> int | None:
    """划分底部区间的 APA 底线：最低的 `ceil(share × count)` 个 APA 中的最高值。"""
    values = sorted(values)
    if not values:
        return None
    count = math.ceil(WEAK_APA_SHARE * len(values))
    return values[max(count, 1) - 1]


def _internal_cover(
    position: str, unused: list[SquadEntry], floor: int | None, wanted: int
) -> list[SquadEntry]:
    if floor is None or wanted == 0:
        return []
    covers = [
        player for player in unused if position in player.positions and player.apa > floor
    ]
    covers.sort(key=lambda player: -player.apa)
    return covers[:wanted]


def _gap_score(floor: int, weak_apas: list[int], missing: int) -> int:
    """仍没有替补的弱球员低于底线的程度：每人 `floor − APA + 1`，求和。"""
    if missing == 0:
        return 0
    weak = sorted(weak_apas)  # 最弱的排在最前
    return sum(floor - apa + 1 for apa in weak[len(weak) - missing :])


def _sell_candidates(
    unused: list[SquadEntry], floor: int | None, settings: GrowthSettings
) -> list[Sale]:
    """出售规则允许的剩余球员及原因：年龄超过 `max_age`，或年龄超过 `sell_age` 且 APA 不高于底线。"""
    max_age = float(settings.max_age)
    sell_age = settings.sell_age_or_default()
    sales: list[Sale] = []
    for player in unused:
        if player.transfer_listed or player.age is None:
            continue
        if player.age > max_age:
            reason = f"over {_number(max_age)} and not in the squad"
        elif player.age > sell_age and floor is not None and player.apa <= floor:
            reason = f"over {_number(sell_age)}, APA {player.apa} <= floor {floor}"
        else:
            continue
        sales.append(Sale(player=player, reason=reason))
    return sales


def _cover_text(covers: list[SquadEntry]) -> str:
    return ", ".join(f"{player.name} (APA {player.apa})" for player in covers)
