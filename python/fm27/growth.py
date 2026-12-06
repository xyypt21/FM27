"""人类经理旗下球员的每月 CA 增长，以及一次结算会带来哪些变化。

每次游戏内月份变化，都会给人类经理执教的每支球队的每名球员增加
`GrowthSettings.monthly_gain` 点 CA，前提是他比 `max_age` 年轻，
且增长不会超过其年龄上限。规则本身位于 `settings.py` 和 `squad.py`；
这里只负责从一次名单读取生成计划，以及调用桥写回。
"""

from __future__ import annotations

from dataclasses import dataclass
from enum import Enum
from typing import TYPE_CHECKING

from fm27.bridge import Bridge, CaChange, Squad
from fm27.date import Ymd, age_tenths_on
from fm27.settings import GrowthSettings, growth_cap, growth_target, month_key as _month_key

if TYPE_CHECKING:
    from fm27.bridge import Player


@dataclass(frozen=True)
class GrowthChange:
    """一名球员的计划变化：身份、当前能力，以及结算后的结果。"""

    uid: int
    name: str
    #: 根据游戏内日期计算的年龄（年 + 十分之一年）；任一日期未知时为 `None`。
    age: float | None
    ca: int
    new_ca: int
    pa: int
    #: 他当前年龄对应的 CA 上限。
    cap: int
    #: 读取他对象时的地址，这样结算时无需再次读取整张球员列表。
    address: int
    shift: int


@dataclass(frozen=True)
class GrowthPlan:
    """一次结算会带来的变化，从当前游戏状态读取。"""

    date: str | None
    #: 受控球队列出的球员数量（每人只计一次），用于状态行。
    considered: int
    #: 变化列表，按年龄从小到大；年龄未知的排在最后。
    changes: tuple[GrowthChange, ...]


def month_key(year: int, month: int) -> int:
    """游戏内月份的可比较编号；日期未知时调用方传 `None`。"""
    return _month_key(year, month)


def ymd(text: str | None) -> Ymd | None:
    """把 `YYYY-MM-DD` 转成 `Ymd`；格式不对时返回 `None`。"""
    if text is None:
        return None
    try:
        year, month, day = (int(part) for part in text.split("-"))
    except (ValueError, TypeError):
        return None
    return Ymd(year, month, day)


def month_key_of(text: str | None) -> int | None:
    """游戏内日期文本的月份编号；日期未知或无法解析时返回 `None`。"""
    date = ymd(text)
    if date is None:
        return None
    return _month_key(date.year, date.month)


def age_on(date_of_birth: str | None, game_date: str | None) -> float | None:
    """名单里的两个日期文本对应的年龄。"""
    birth = ymd(date_of_birth)
    today = ymd(game_date)
    if birth is None or today is None:
        return None
    return age_tenths_on(birth, today)


def plan_growth(squad: Squad, settings: GrowthSettings) -> GrowthPlan:
    """为一份名单生成计划：按 UID 去重，只保留能增长的球员。仅读取。"""
    settings.validate()
    seen: set[int] = set()
    changes: list[GrowthChange] = []
    for player in squad.players:
        if player.uid in seen:
            continue
        seen.add(player.uid)
        age = age_on(player.date_of_birth, squad.game_date)
        if age is None:
            continue
        new_ca = growth_target(player.current_ability, player.potential_ability, age, settings)
        if new_ca is None:
            continue
        changes.append(_change(player, age, new_ca, settings))
    changes.sort(key=lambda change: change.age if change.age is not None else float("inf"))
    return GrowthPlan(date=squad.game_date, considered=len(seen), changes=tuple(changes))


def _change(player: Player, age: float, new_ca: int, settings: GrowthSettings) -> GrowthChange:
    return GrowthChange(
        uid=player.uid,
        name=player.name,
        age=age,
        ca=player.current_ability,
        new_ca=new_ca,
        pa=player.potential_ability,
        cap=growth_cap(age, player.potential_ability, settings.cap),
        address=player.address,
        shift=player.shift,
    )


def settle(bridge: Bridge, plan: GrowthPlan) -> tuple[tuple[GrowthChange, ...], tuple[str, ...]]:
    """写入计划中的新 CA，并逐项校验。返回写入成功的变化和失败说明。

    每个变化都带有读取时的地址，因此不会重新读取球员列表；自计划生成后已移动
    或 CA 已变化的球员会被跳过。仅在会话允许写入时执行。
    """
    if not bridge.status().writes_allowed:
        raise RuntimeError("the editor cannot write to this build")
    result = bridge.write_ca(
        [
            CaChange(
                uid=change.uid,
                address=change.address,
                shift=change.shift,
                ca=change.ca,
                new_ca=change.new_ca,
            )
            for change in plan.changes
        ]
    )
    written_uids = {written.uid for written in result.written}
    names = {change.uid: change.name for change in plan.changes}
    written = tuple(change for change in plan.changes if change.uid in written_uids)
    failed = tuple(f"{names.get(failure.uid, failure.uid)}: {failure.reason}" for failure in result.failed)
    return written, failed


class Step(Enum):
    """一次轮询要做什么；只依赖普通值，因此无需游戏也能测试。"""

    IDLE = "idle"
    #: 第一次读到月份：记住它，但不写入。
    REMEMBER = "remember"
    #: 游戏的读档计数变化：忘记当前月份，等待下一个月。
    RESET = "reset"
    #: 游戏内月份向前推进：生成计划、写入，并记住新的月份。
    SETTLE = "settle"


def decide(
    loads: tuple[int | None, int | None],
    last_month: int | None,
    key: int | None,
) -> Step:
    """轮询的判定。读档只认游戏自己的计数器；没有读档而月份倒退时不写入。"""
    then, now = loads
    if then is not None and now is not None and now != then:
        return Step.RESET
    if last_month is None and key is not None:
        return Step.REMEMBER
    if last_month is not None and key is not None and key > last_month:
        return Step.SETTLE
    return Step.IDLE
