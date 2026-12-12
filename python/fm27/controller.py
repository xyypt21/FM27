"""桥会话、增长计划、自动写入和月份监视。

`Controller` 不直接输出：日志通过构造时传入的回调交给调用方，所以状态机可以
单独测试。`cli.py watch` 只负责实现回调、定时调用 `tick` 和处理退出。
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import replace

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge, BridgeError
from .model import Observation, Player, Status
from .monitor import MonthAction, MonthError, compare

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Controller:
    """管理桥的启动与关闭、增长计划、自动写入和每月轮询。

    保存当前桥、基线观察和增长参数。所有运行日志都通过构造时传入的回调发出。

    Attributes:
        players: 最近一次读到的球员；写入成功后 CA 同步更新，只读。
        _bridge: 当前桥进程；未启动时为 `None`。
        _baseline: 上一次月份观察，用于和下一轮比较。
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
        self._baseline: Observation | None = None
        self._waiting_for_date = False
        self._delta = delta
        self._ages = ages
        self.players: tuple[Player, ...] = ()
        self._log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def tick(self) -> Status | None:
        """执行一次月份检查；错误写进日志，不抛给调用方。

        这里只负责连接桥和捕获异常；日期判断、基线和写入分别在
        `_check_month()`、`_start_watching()`、`_reload()` 和 `_grow()` 里。
        `MonthError` 会重置基线，其他异常每轮都记录，不做去重。

        Returns:
            本轮读到的 `Status`；桥不可用或读取失败时为 `None`。
        """
        status: Status | None = None
        try:
            if self._bridge is None:
                self._bridge = Bridge.start()
                self._log("started the bridge; connecting read-only")
            bridge = self._bridge
            try:
                status = bridge.status()
            except (BridgeError, OSError):
                self.close()
                raise
            self._check_month(bridge, status)
        except MonthError as error:
            self._baseline = None
            self._log(f"month check failed: {error}; baseline reset")
        except (
            BridgeError,
            OSError,
            ValueError,
            KeyError,
            TypeError,
            RuntimeError,
        ) as error:
            self._log(f"watch error: {error}")
        return status

    def _check_month(self, bridge: Bridge, status: Status) -> None:
        """根据日期和基线选择这一轮的动作。"""
        now = Observation.from_status(status)
        if now is None:
            if not self._waiting_for_date:
                self._log("waiting for the in-game date")
                self._waiting_for_date = True
            return
        self._waiting_for_date = False

        if self._baseline is None:
            self._start_watching(bridge, now)
            return

        action = compare(self._baseline, now)
        self._baseline = now
        if action is MonthAction.LOADED:
            self._reload(bridge, now)
        elif action is MonthAction.ADVANCED:
            self._grow(bridge, now)

    def _start_watching(self, bridge: Bridge, now: Observation) -> None:
        """首次读到日期：读取球员、记录基线和开始日志。"""
        players = bridge.players()
        self.players = players
        self._log(f"loaded {len(players)} players")
        self._baseline = now
        self._log(f"watching from {now.label()}")

    def _reload(self, bridge: Bridge, now: Observation) -> None:
        """读档后重新读取球员并重置基线。"""
        players = bridge.players()
        self.players = players
        self._log(
            f"save loaded; reloaded {len(players)} players, "
            f"baseline reset to {now.label()}"
        )

    def _grow(self, bridge: Bridge, now: Observation) -> None:
        """月份前进：生成计划并写入。"""
        players = bridge.players()
        self.players = players
        changes = boost.plan(players, self._delta, self._ages)
        self._log(
            f"{now.label()}: month advanced; "
            f"{len(changes)} players would gain CA"
        )
        if not changes:
            self._log(f"{now.label()}: no CA changes")
            return

        result = bridge.write_ca(changes)
        self.players = tuple(
            replace(
                player,
                current_ability=result.written.get(
                    player.uid, player.current_ability
                ),
            )
            for player in players
        )
        if result.failed:
            reasons = "; ".join(
                f"{uid}: {reason}"
                for uid, reason in list(result.failed.items())[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._log(f"wrote CA for {len(result.written)} players")
        self._log(f"{now.label()}: wrote CA automatically")

    def close(self) -> None:
        """关闭桥进程并丢弃引用；可重复调用。"""
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None
