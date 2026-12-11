"""桥会话、增长计划、自动写入和月份监视。

`Controller` 不直接输出：日志通过 `Listener.on_log` 交给调用方，所以状态机可以
单独测试。`cli.py watch` 只负责实现回调、定时调用 `tick` 和处理退出。
"""

from __future__ import annotations

from collections.abc import Iterable
from typing import Protocol

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge, BridgeError
from .model import CaChange, Observation, Player
from .monitor import MonthAction, MonthError, compare

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Listener(Protocol):
    """调用方需要实现的数据回调。

    `Controller` 只调用这个方法，不直接操作输出。
    """

    def on_log(self, message: str) -> None:
        """报告一条运行日志。"""
        ...


class Controller:
    """管理桥的启动与关闭、增长计划、自动写入和每月轮询。

    保存当前桥、基线观察和增长参数。所有运行日志都通过构造时传入的 `Listener`
    发出。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _baseline: 上一次月份观察，用于和下一轮比较。
    """

    def __init__(
        self,
        listener: Listener,
        delta: int = DEFAULT_DELTA,
        ages: AbilityAges = DEFAULT_AGES,
    ) -> None:
        """创建控制器，但不启动桥。

        Args:
            listener: 接收日志的回调。
            delta: 每月增加的 CA。
            ages: 四个年龄档。
        """
        self._listener = listener
        self._bridge: Bridge | None = None
        self._baseline: Observation | None = None
        self._waiting_for_date = False
        self._delta = delta
        self._ages = ages
        self._listener.on_log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def tick(self) -> None:
        """执行一次月份检查；错误写进日志，不抛给调用方。

        顺序是：确保桥已启动、读状态、转成 `Observation`、首次读取球员并记录
        人数、记录基线、和基线比较。比较结果的处理：

        - `LOADED`：清空状态，重新读球员并重置基线；
        - `ADVANCED`：重新生成计划；有计划就先复查状态，再写入，没有就记录
          `no CA changes`；
        - `UNCHANGED`：什么也不做。

        没有日期时只在第一次记录 `waiting for the in-game date`。`MonthError`
        会重置基线并把原因写进日志；其他异常每轮都记录，不做去重。
        """
        try:
            bridge = self._ensure_bridge()
            try:
                status = bridge.status()
            except (BridgeError, OSError):
                self._close_bridge()
                raise
            now = Observation.from_status(status)
            if now is None:
                if not self._waiting_for_date:
                    self._listener.on_log("waiting for the in-game date")
                    self._waiting_for_date = True
                return
            self._waiting_for_date = False

            if self._baseline is None:
                players = self._require_bridge().players()
                changes = self._plan(players)
                self._listener.on_log(
                    f"loaded {len(players)} players; "
                    f"{len(changes)} would gain CA"
                )
                self._baseline = now
                self._listener.on_log(f"watching from {now.label()}")
                return

            action = compare(self._baseline, now)
            self._baseline = now
            if action is MonthAction.LOADED:
                players = self._require_bridge().players()
                self._listener.on_log(
                    f"save loaded; reloaded {len(players)} players, "
                    f"baseline reset to {now.label()}"
                )
            elif action is MonthAction.ADVANCED:
                changes = self._plan()
                self._listener.on_log(
                    f"{now.label()}: month advanced; "
                    f"{len(changes)} players would gain CA"
                )
                if not changes:
                    self._listener.on_log(f"{now.label()}: no CA changes")
                    return
                latest = bridge.status()
                before = Observation.from_status(status)
                after = Observation.from_status(latest)
                if before is None or before != after:
                    raise RuntimeError(
                        "the game state changed since the plan was generated; "
                        "plan again"
                    )
                result = bridge.write_ca(changes)
                if result.failed:
                    reasons = "; ".join(
                        f"{uid}: {reason}"
                        for uid, reason in list(result.failed.items())[:3]
                    )
                    raise RuntimeError(
                        f"{len(result.failed)} writes failed: {reasons}"
                    )
                self._listener.on_log(
                    f"wrote CA for {len(result.written)} players"
                )
                self._listener.on_log(f"{now.label()}: wrote CA automatically")
        except MonthError as error:
            self._baseline = None
            self._listener.on_log(
                f"month check failed: {error}; baseline reset"
            )
        except (
            BridgeError,
            OSError,
            ValueError,
            KeyError,
            TypeError,
            RuntimeError,
        ) as error:
            self._listener.on_log(f"watch error: {error}")

    def close(self) -> None:
        """关闭桥进程并丢弃引用；可重复调用。"""
        self._close_bridge()

    def _ensure_bridge(self) -> Bridge:
        """返回当前桥；没有时启动一个。"""
        if self._bridge is not None:
            return self._bridge
        bridge = Bridge.start()
        self._bridge = bridge
        self._listener.on_log("started the bridge; connecting read-only")
        return bridge

    def _plan(
        self,
        players: Iterable[Player] | None = None,
    ) -> tuple[CaChange, ...]:
        """生成计划；不传球员时重新读取。"""
        if players is None:
            players = self._require_bridge().players()
        return boost.plan(players, self._delta, self._ages)

    def _require_bridge(self) -> Bridge:
        """返回当前桥；未启动时抛出 `BridgeError`。"""
        if self._bridge is None:
            raise BridgeError("the bridge is not running")
        return self._bridge

    def _close_bridge(self) -> None:
        """关闭桥并清空引用。"""
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None
