"""月份状态机：比较日期，决定等待、重读还是写入。

桥会话和增长计算在 `bridge_session.py`。`Controller` 只保存基线和等待状态，所有
日志通过构造时传入的回调发出。
"""

from __future__ import annotations

from collections.abc import Callable

from .bridge_session import Session
from .config import (
    DEFAULT_AGES,
    DEFAULT_DELTA,
    DEFAULT_FORMATION,
    Formation,
)
from .growth import Ages
from .lineup import LineupRow
from .monitor import MonthError, is_loaded, load_changed, month_step
from .records import CaChange, Status

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Controller:
    """按月份驱动桥会话。

    保存基线状态和增长参数。桥出错时异常向上抛出，由调用方退出程序，不再
    自动重连。

    Attributes:
        _session: 桥会话和增长参数。
        _baseline: 上一次月份状态，用于和下一轮比较。
        _waiting_for_save: 是否已经记录过“等待读档”，避免每轮刷日志。
    """

    def __init__(
        self,
        log: Callable[[str], None],
        delta: int = DEFAULT_DELTA,
        ages: Ages = DEFAULT_AGES,
        formation: Formation = DEFAULT_FORMATION,
    ) -> None:
        """创建控制器，但不启动桥。

        Args:
            log: 接收日志的回调。
            delta: 每月增加的 CA。
            ages: 四个年龄档。
            formation: 位置和人数。
        """
        self._log = log
        self._session = Session(log, delta, ages, formation)
        self._baseline: Status | None = None
        self._waiting_for_save = False

    def update(
        self,
        delta: int,
        ages: Ages,
        formation: Formation = DEFAULT_FORMATION,
    ) -> None:
        """更新增长参数和阵型，下一轮 `tick` 生效。

        Args:
            delta: 每月增加的 CA。
            ages: 四个年龄档。
            formation: 位置和人数。
        """
        self._session.update(delta, ages, formation)

    def tick(self) -> Status:
        """执行一次月份检查；桥错误向上抛出。

        第一次调用时启动桥。日期判断、基线和写入分别在 `_check_month()`、
        `_start_watching()`、`_reload()` 和 `_grow()` 里。`MonthError` 会重置
        基线后继续，其他异常交给调用方退出程序。

        Returns:
            本轮读到的 `Status`。

        Raises:
            BridgeError: 桥启动或读取失败。
            OSError: 桥进程的管道读写失败。
            RuntimeError: 有 CA 写入失败。
        """
        status = self._session.status()
        try:
            self._check_month(status)
        except MonthError as error:
            self._baseline = None
            self._log(f"month check failed: {error}; baseline reset")
        return status

    def preview(self, status: Status) -> tuple[CaChange, ...]:
        """读取球员并按当前参数计算会增长的计划，不写入。

        未读档时直接返回空计划；可以每轮 `tick` 之后调用，用于网页预览。

        Args:
            status: 本轮 `tick` 返回的状态。

        Returns:
            按当前 `delta` 和年龄档会增长的球员；已达到上限的不出现。

        Raises:
            BridgeError: 读取失败或桥不可用。
            OSError: 桥进程的管道读写失败。
        """
        if not is_loaded(status):
            return ()
        return self._session.preview()

    def report(
        self, status: Status
    ) -> tuple[tuple[CaChange, ...], tuple[LineupRow, ...]]:
        """读取球员，同时返回增长计划和阵容表，不写入。

        未读档时两者都为空，和 `preview` 一样可以每轮 `tick` 后调用。

        Args:
            status: 本轮 `tick` 返回的状态。

        Returns:
            增长计划和阵容位置行。

        Raises:
            BridgeError: 读取失败或桥不可用。
            OSError: 桥进程的管道读写失败。
        """
        if not is_loaded(status):
            return (), ()
        return self._session.report()

    def _check_month(self, status: Status) -> None:
        """根据日期和基线选择这一轮的动作。"""
        if not is_loaded(status):
            if not self._waiting_for_save:
                self._log("waiting for a loaded save")
                self._waiting_for_save = True
            return
        self._waiting_for_save = False

        if self._baseline is None:
            self._start_watching(status)
            return

        previous = self._baseline
        self._baseline = status
        if load_changed(previous, status):
            self._reload(status)
        elif month_step(previous, status) == 1:
            self._grow(status)

    def _start_watching(self, status: Status) -> None:
        """首次读到日期：读取球员、记录基线并记一行开始日志。"""
        players = self._session.players()
        self._baseline = status
        self._log(
            f"watching from {status.game_date}; loaded {len(players)} players"
        )

    def _reload(self, status: Status) -> None:
        """读档后重新读取球员并重置基线。"""
        players = self._session.players()
        self._log(
            f"save loaded; reloaded {len(players)} players, "
            f"baseline reset to {status.game_date}"
        )

    def _grow(self, status: Status) -> None:
        """月份前进：生成计划并写入。"""
        changes = self.preview(status)
        if not changes:
            self._log(f"{status.game_date}: no CA changes")
            return

        result = self._session.write(changes)
        if result.failed:
            reasons = "; ".join(
                f"{uid}: {reason}"
                for uid, reason in list(result.failed.items())[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._log(
            f"{status.game_date}: wrote CA for {len(result.written)} players"
        )
