"""月份监视：比较前后两次状态，决定是否进入下一轮增长。

这里只做比较，不读游戏、不写 CA，也不负责 10 秒定时。轮询由 `cli.py watch`
驱动，每次把上一次状态作为 `previous`、新状态作为 `current`。
"""

from __future__ import annotations

from .model import Status


class MonthError(RuntimeError):
    """日期倒退或一次跨过多个月。

    `Controller` 捕获后重置基线，等待下一次状态。
    """


def has_date(status: Status) -> bool:
    """判断状态是否带有可比较的年月。

    Args:
        status: 一轮游戏状态。

    Returns:
        年、月都可用时返回 `True`。
    """
    return status.year is not None and status.month is not None


def is_loaded(status: Status) -> bool:
    """判断游戏是否已经读档。

    Args:
        status: 一轮游戏状态。

    Returns:
        有可比较的年月且存档计数可用时返回 `True`。
    """
    return has_date(status) and status.loads is not None


def month_step(previous: Status, current: Status) -> int:
    """返回月份前进的步数。

    Args:
        previous: 上一次状态。
        current: 这一次状态。

    Returns:
        `0` 表示月份没变，`1` 表示正好前进一个月。

    Raises:
        ValueError: 任一次状态没有可用的年月。
        MonthError: 月份差大于 1（跳月）或小于 0（日期倒退）。
    """
    if not (has_date(previous) and has_date(current)):
        raise ValueError("the game date is not available")

    gap = (current.year - previous.year) * 12 + current.month - previous.month
    if gap in (0, 1):
        return gap
    if gap > 1:
        raise MonthError(
            f"month jumped from {previous.game_date} to {current.game_date}; "
            "expected one month at a time"
        )
    raise MonthError(
        f"date moved back from {previous.game_date} to {current.game_date}"
    )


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
