"""桥会话、增长计划、自动写入和月份监视。

`Controller` 不直接输出：日志通过构造时传入的回调交给调用方，所以状态机可以
单独测试。网页端把 `state.log` 作为回调传入，终端和网页因此拿到相同的日志。
"""

from __future__ import annotations

from collections.abc import Callable

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge
from .model import CaChange, Status
from .monitor import MonthError, is_loaded, load_changed, month_step

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Controller:
    """管理桥的启动、增长计划、自动写入和每月轮询。

    保存当前桥、基线状态和增长参数。所有运行日志都通过构造时传入的回调发出。
    桥出错时异常向上抛出，由调用方退出程序，不再自动重连。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _baseline: 上一次月份状态，用于和下一轮比较。
        _growth: 当前的 `delta` 和四个年龄档，整块替换。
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
        self._waiting_for_save = False
        self._growth: tuple[int, AbilityAges] = (delta, ages)
        self._log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def update(self, delta: int, ages: AbilityAges) -> None:
        """更新增长参数，下一轮 `tick` 生效。

        Args:
            delta: 每月增加的 CA。
            ages: 四个年龄档。
        """
        self._growth = (delta, ages)
        self._log(
            "growth settings updated: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def _ensure_bridge(self) -> Bridge:
        """返回当前桥；未启动时先启动并记一行日志。

        Returns:
            已启动的桥。

        Raises:
            BridgeError: 桥可执行文件不存在。
        """
        if self._bridge is None:
            self._bridge = Bridge.start()
            self._log("started the bridge; connecting read-only")
        return self._bridge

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
        bridge = self._ensure_bridge()
        status = bridge.status()
        try:
            self._check_month(bridge, status)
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
        players = self._ensure_bridge().players()
        delta, ages = self._growth
        return boost.plan(players, delta, ages)

    def _check_month(self, bridge: Bridge, status: Status) -> None:
        """根据日期和基线选择这一轮的动作。"""
        if not is_loaded(status):
            if not self._waiting_for_save:
                self._log("waiting for a loaded save")
                self._waiting_for_save = True
            return
        self._waiting_for_save = False

        if self._baseline is None:
            self._start_watching(bridge, status)
            return

        previous = self._baseline
        self._baseline = status
        if load_changed(previous, status):
            self._reload(bridge, status)
        elif month_step(previous, status) == 1:
            self._grow(bridge, status)

    def _start_watching(self, bridge: Bridge, now: Status) -> None:
        """首次读到日期：读取球员、记录基线并记一行开始日志。"""
        players = bridge.players()
        self._baseline = now
        self._log(f"watching from {now.game_date}; loaded {len(players)} players")

    def _reload(self, bridge: Bridge, now: Status) -> None:
        """读档后重新读取球员并重置基线。"""
        players = bridge.players()
        self._log(
            f"save loaded; reloaded {len(players)} players, "
            f"baseline reset to {now.game_date}"
        )

    def _grow(self, bridge: Bridge, now: Status) -> None:
        """月份前进：生成计划并写入。"""
        players = bridge.players()
        delta, ages = self._growth
        changes = boost.plan(players, delta, ages)
        if not changes:
            self._log(f"{now.game_date}: no CA changes")
            return

        result = bridge.write_ca(changes)
        if result.failed:
            reasons = "; ".join(
                f"{uid}: {reason}"
                for uid, reason in list(result.failed.items())[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._log(f"{now.game_date}: wrote CA for {len(result.written)} players")
