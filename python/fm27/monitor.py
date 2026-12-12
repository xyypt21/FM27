"""月份监视：比较前后两次状态，决定是否进入下一轮增长。

这里只做比较，不读游戏、不写 CA，也不负责 10 秒定时。轮询由 `cli.py watch`
驱动，每次把上一次状态作为 `previous`、新状态作为 `current`。
"""

from __future__ import annotations

from enum import Enum

from .model import Status


class MonthError(RuntimeError):
    """日期倒退或一次跨过多个月。

    `Controller` 捕获后重置基线，等待下一次状态。
    """


class MonthAction(Enum):
    """一次月份比较的结果。

    Attributes:
        UNCHANGED: 月份没变，什么也不做。
        LOADED: 存档计数变化，说明读了存档或重启了游戏。
        ADVANCED: 月份正好前进一个月，可以计算并写入增长。
    """

    UNCHANGED = "unchanged"
    LOADED = "loaded"
    ADVANCED = "advanced"


def month_label(status: Status) -> str:
    """返回 `YYYY-MM` 形式的月份标签。

    Args:
        status: 一轮游戏状态。

    Returns:
        月份标签；没有可用年月时返回 `"unknown"`。
    """
    if status.year is None or status.month is None:
        return "unknown"
    return f"{status.year:04}-{status.month:02}"


def compare(previous: Status, current: Status) -> MonthAction:
    """比较两轮状态。

    判断顺序固定：先检查读档，再比较月份差。读档优先，所以读档后即使日期也
    变了，也不会误判成一次增长。

    Args:
        previous: 上一次状态。
        current: 这一次状态。

    Returns:
        `UNCHANGED`、`LOADED` 或 `ADVANCED`。

    Raises:
        MonthError: 月份差大于 1（跳月）或小于 0（日期倒退）。
    """
    if current.load_changed(previous):
        return MonthAction.LOADED

    gap = current.months_since(previous)
    if gap == 0:
        return MonthAction.UNCHANGED
    if gap == 1:
        return MonthAction.ADVANCED
    if gap > 1:
        raise MonthError(
            f"month jumped from {month_label(previous)} to {month_label(current)}; "
            "expected one month at a time"
        )
    raise MonthError(
        f"date moved back from {month_label(previous)} to {month_label(current)}"
    )
