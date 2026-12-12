"""桥会话、增长计划、自动写入和月份监视。

`Controller` 不直接输出：日志通过构造时传入的回调交给调用方，所以状态机可以
单独测试。`cli.py watch` 只负责实现回调、定时调用 `tick` 和处理退出。
"""

from __future__ import annotations

from collections.abc import Callable

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge
from .model import Status
from .monitor import MonthAction, MonthError, compare, month_label

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Controller:
    """管理桥的启动、增长计划、自动写入和每月轮询。

    保存当前桥、基线状态和增长参数。所有运行日志都通过构造时传入的回调发出。
    桥出错时异常向上抛出，由调用方退出程序，不再自动重连。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _baseline: 上一次月份状态，用于和下一轮比较。
    """

    def __init__(
        self,
        log: Callable[[str], None],
        delta: int = DEFAULT_DELTA,
        ages: AbilityAges = DEFAULT_AGES,
    ) -> None:
        """创建控制器，但不启动桥。

        Args:
            log: 接收日志的回调。
            delta: 每月增加的 CA。
            ages: 四个年龄档。
        """
        self._log = log
        self._bridge: Bridge | None = None
        self._baseline: Status | None = None
        self._waiting_for_date = False
        self._delta = delta
        self._ages = ages
        self._log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def tick(self) -> Status:
        """执行一次月份检查；桥错误向上抛出。

        第一次调用时启动桥。日期判断、基线和写入分别在 `_check_month()`、
        `_start_watching()`、`_reload()` 和 `_grow()` 里。`MonthError` 会重置
        基线后继续，其他异常交给调用方退出程序。

        Returns:
            本轮读到的 `Status`。

        Raises:
            BridgeError: 桥启动、读取或写入失败。
            OSError: 桥进程的管道读写失败。
            RuntimeError: 有 CA 写入失败。
        """
        if self._bridge is None:
            self._bridge = Bridge.start()
            self._log("started the bridge; connecting read-only")
        bridge = self._bridge
        status = bridge.status()
        try:
            self._check_month(bridge, status)
        except MonthError as error:
            self._baseline = None
            self._log(f"month check failed: {error}; baseline reset")
        return status

    def _check_month(self, bridge: Bridge, status: Status) -> None:
        """根据日期和基线选择这一轮的动作。"""
        if status.year is None or status.month is None:
            if not self._waiting_for_date:
                self._log("waiting for the in-game date")
                self._waiting_for_date = True
            return
        self._waiting_for_date = False

        if self._baseline is None:
            self._start_watching(bridge, status)
            return

        action = compare(self._baseline, status)
        self._baseline = status
        if action is MonthAction.LOADED:
            self._reload(bridge, status)
        elif action is MonthAction.ADVANCED:
            self._grow(bridge, status)

    def _start_watching(self, bridge: Bridge, now: Status) -> None:
        """首次读到日期：读取球员、记录基线和开始日志。"""
        players = bridge.players()
        self._log(f"loaded {len(players)} players")
        self._baseline = now
        self._log(f"watching from {month_label(now)}")

    def _reload(self, bridge: Bridge, now: Status) -> None:
        """读档后重新读取球员并重置基线。"""
        players = bridge.players()
        self._log(
            f"save loaded; reloaded {len(players)} players, "
            f"baseline reset to {month_label(now)}"
        )

    def _grow(self, bridge: Bridge, now: Status) -> None:
        """月份前进：生成计划并写入。"""
        players = bridge.players()
        changes = boost.plan(players, self._delta, self._ages)
        if not changes:
            self._log(f"{month_label(now)}: no CA changes")
            return

        result = bridge.write_ca(changes)
        if result.failed:
            reasons = "; ".join(
                f"{uid}: {reason}"
                for uid, reason in list(result.failed.items())[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._log(f"{month_label(now)}: wrote CA for {len(result.written)} players")
