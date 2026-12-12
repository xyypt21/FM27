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


def months_since(previous: Status, current: Status) -> int:
    """计算两轮状态之间的月份差。

    Args:
        previous: 上一次状态。
        current: 这一次状态。

    Returns:
        月份差；负数表示日期倒退。

    Raises:
        ValueError: 任一次状态没有可用的年月。
    """
    if (
        previous.year is None
        or previous.month is None
        or current.year is None
        or current.month is None
    ):
        raise ValueError("the game date is not available")
    return (current.year - previous.year) * 12 + current.month - previous.month


def load_changed(previous: Status, current: Status) -> bool:
    """判断两轮状态之间是否读过存档。

    Args:
        previous: 上一次状态。
        current: 这一次状态。

    Returns:
        两次 `loads` 都有值且不相等时返回 `True`；任一次读不到存档数时
        无法判断，返回 `False`。
    """
    return (
        previous.loads is not None
        and current.loads is not None
        and previous.loads != current.loads
    )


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
    if load_changed(previous, current):
        return MonthAction.LOADED

    gap = months_since(previous, current)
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
