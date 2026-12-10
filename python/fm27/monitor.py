"""月份监视：比较游戏日期和存档计数，决定是否进入下一轮增长。"""

from __future__ import annotations

from enum import Enum

from .model import Observation


class MonthError(RuntimeError):
    """日期倒退或一次跨过多个月。"""


class MonthAction(Enum):
    UNCHANGED = "unchanged"
    LOADED = "loaded"
    ADVANCED = "advanced"


def compare(previous: Observation, current: Observation) -> MonthAction:
    """比较两轮观察；允许月份不变、前进一个月或检测到读档。"""
    if current.load_changed(previous):
        return MonthAction.LOADED

    gap = current.months_since(previous)
    if gap == 0:
        return MonthAction.UNCHANGED
    if gap == 1:
        return MonthAction.ADVANCED
    if gap > 1:
        raise MonthError(
            f"month jumped from {previous.label()} to {current.label()}; "
            "expected one month at a time"
        )
    raise MonthError(
        f"date moved back from {previous.label()} to {current.label()}"
    )
