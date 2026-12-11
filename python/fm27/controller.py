"""桥会话、预览计划、自动写入和月份监视。

`Controller` 不直接输出：状态、人数、预览和日志都通过 `Listener` 回调交给调用
方，所以状态机可以单独测试。`cli.py watch` 只负责实现回调、定时调用 `tick` 和
处理退出。
"""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from typing import Protocol

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge, BridgeError
from .model import Change, Observation, Player, Status, WriteResult
from .monitor import MonthAction, MonthError, compare

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Listener(Protocol):
    """调用方需要实现的数据回调。

    `Controller` 只调用这四个方法，不直接操作输出。
    """

    def on_status(self, status: Status | None) -> None:
        """报告一次状态；读不到游戏状态时为 `None`。"""
        ...

    def on_counts(self, players: int, changes: int) -> None:
        """报告球员总数和预计增长人数。"""
        ...

    def on_preview(self, changes: Sequence[Change], select: bool) -> None:
        """报告新计划；`select` 为真表示这次预览值得显示。"""
        ...

    def on_log(self, message: str) -> None:
        """报告一条运行日志。"""
        ...


def same_state(left: Status | None, right: Status | None) -> bool:
    """比较两次状态是否还是同一个月、同一个存档。

    Args:
        left: 一次状态，通常是预览时记录的。
        right: 另一次状态，通常是写入前重新读取的。

    Returns:
        把两者都转成 `Observation` 后相等时返回 `True`；任意一边为空或没有
        日期时返回 `False`。重复读取不影响结果。
    """
    if left is None or right is None:
        return False
    before = Observation.from_status(left)
    now = Observation.from_status(right)
    return before is not None and before == now


class Controller:
    """管理桥的启动与关闭、预览计划、自动写入和每月轮询。

    保存当前桥、基线观察、待写计划、增长参数和两个人数。所有运行日志和状态
    变化都通过构造时传入的 `Listener` 发出。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _baseline: 上一次月份观察，用于和下一轮比较。
        _pending_changes: 当前预览计划。
        _pending_status: 生成预览时的状态，写入前用来确认没有过期。
    """

    def __init__(self, listener: Listener) -> None:
        """创建控制器，但不启动桥。

        Args:
            listener: 接收状态、人数、预览和日志的回调。
        """
        self._listener = listener
        self._bridge: Bridge | None = None
        self._baseline: Observation | None = None
        self._pending_changes: tuple[Change, ...] = ()
        self._pending_status: Status | None = None
        self._players_loaded = False
        self._last_watch_error: str | None = None
        self._waiting_for_date = False
        self._player_count = 0
        self._preview_count = 0
        self._delta = DEFAULT_DELTA
        self._ages = DEFAULT_AGES

    def settings(self) -> tuple[int, AbilityAges]:
        """返回当前的 `delta` 和年龄档。"""
        return self._delta, self._ages

    def apply_settings(self, delta: int, ages: AbilityAges) -> None:
        """更新增长参数并记录一条日志。

        Args:
            delta: 每月增加的 CA。
            ages: 四个年龄档。
        """
        self._delta = delta
        self._ages = ages
        self._listener.on_log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def write_pending(self) -> WriteResult:
        """写入当前预览，通常由 `tick` 在月份前进后调用。

        顺序是：确认有预览、重新读状态并用 `same_state` 确认没有过期、调用
        `bridge.write_ca`、处理单条失败、清空预览并安静地重读球员。

        Returns:
            整批写入结果。

        Raises:
            RuntimeError: 没有待写计划、游戏状态在预览后变化，或有球员写入
                失败。失败时只把前三条原因拼进错误信息，已成功的条目不会回滚，
                失败的条目也不会重试。
        """
        self._ensure_bridge()
        bridge = self._require_bridge()
        changes = self._pending_changes
        expected = self._pending_status
        if not changes or expected is None:
            raise RuntimeError("preview first; there is nothing to write")

        status = bridge.status()
        self._listener.on_status(status)
        if not same_state(status, expected):
            self._clear_pending()
            raise RuntimeError("the game state changed since the preview; preview again")

        result = bridge.write_ca(changes)
        if result.failed:
            self._clear_pending()
            reasons = "; ".join(
                f"{uid}: {reason}" for uid, reason in list(result.failed.items())[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._clear_pending()
        self._set_preview((), select=False)
        self._listener.on_log(f"wrote CA for {len(result.written)} players")
        self._load_players_quietly()
        return result

    def tick(self) -> None:
        """执行一次月份检查；错误写进日志，不抛给调用方。

        顺序是：确保桥已启动、读状态、转成 `Observation`、首次读取球员并生成
        预览、记录基线、和基线比较。比较结果的处理：

        - `LOADED`：清空待写计划和预览，重新读球员并重置基线；
        - `ADVANCED`：重新生成计划，有计划就调用 `write_pending`，没有就记录
          `no CA changes`；
        - `UNCHANGED`：什么也不做。

        没有日期时只在第一次记录 `waiting for the in-game date`。`MonthError`
        会重置基线、清空计划并把原因写进日志；其他异常只在错误文字变化时记一
        次，避免游戏未运行时每 10 秒刷屏。
        """
        try:
            bridge = self._ensure_bridge()
            try:
                status = bridge.status()
            except (BridgeError, OSError):
                self._close_bridge()
                raise
            self._listener.on_status(status)
            now = Observation.from_status(status)
            if now is None:
                if not self._waiting_for_date:
                    self._listener.on_log("waiting for the in-game date")
                    self._waiting_for_date = True
                return
            self._waiting_for_date = False

            if not self._players_loaded:
                players = self._load_players()
                changes = self._plan(status, players)
                self._listener.on_log(
                    f"loaded {len(players)} players; "
                    f"{len(changes)} would gain CA"
                )

            if self._baseline is None:
                self._baseline = now
                self._listener.on_log(f"watching from {now.label()}")
                return

            action = compare(self._baseline, now)
            self._baseline = now
            if action is MonthAction.LOADED:
                self._clear_pending()
                self._set_preview((), select=False)
                players = self._load_players()
                self._listener.on_log(
                    f"save loaded; reloaded {len(players)} players, "
                    f"baseline reset to {now.label()}"
                )
            elif action is MonthAction.ADVANCED:
                changes = self._plan(status)
                self._listener.on_log(
                    f"{now.label()}: month advanced; "
                    f"{len(changes)} players would gain CA"
                )
                if changes:
                    self.write_pending()
                    self._listener.on_log(f"{now.label()}: wrote CA automatically")
                else:
                    self._listener.on_log(f"{now.label()}: no CA changes")
            self._last_watch_error = None
        except MonthError as error:
            self._baseline = None
            self._clear_pending()
            self._set_preview((), select=False)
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
            message = str(error)
            if message != self._last_watch_error:
                self._listener.on_log(f"watch error: {message}")
                self._last_watch_error = message

    def close(self) -> None:
        """关闭桥进程并丢弃引用；可重复调用。"""
        self._close_bridge()

    def _ensure_bridge(self) -> Bridge:
        """返回当前桥；没有时启动一个并复位球员缓存。"""
        if self._bridge is not None:
            return self._bridge
        bridge = Bridge.start()
        self._bridge = bridge
        self._players_loaded = False
        self._listener.on_log("started the bridge; connecting read-only")
        return bridge

    def _load_players(self) -> tuple[Player, ...]:
        """读取球员、更新人数，并标记球员已经加载。"""
        players = self._require_bridge().players()
        self._count_players(players)
        self._players_loaded = True
        return players

    def _count_players(self, players: Iterable[Player]) -> None:
        """更新球员总人数并通知监听器。"""
        self._player_count = len(tuple(players))
        self._emit_counts()

    def _plan(
        self,
        status: Status,
        players: Iterable[Player] | None = None,
    ) -> tuple[Change, ...]:
        """生成计划、记录对应状态并推送预览。"""
        if players is None:
            players = self._require_bridge().players()
        changes = boost.plan(players, self._delta, self._ages)
        self._pending_changes = changes
        self._pending_status = status
        self._set_preview(changes, select=True)
        return changes

    def _set_preview(self, changes: Iterable[Change], select: bool) -> None:
        """更新预览人数并通知监听器。"""
        ordered = tuple(changes)
        self._preview_count = len(ordered)
        self._listener.on_preview(ordered, select)
        self._emit_counts()

    def _load_players_quietly(self) -> None:
        """重读球员；失败只记日志，不影响已经完成的写入。"""
        try:
            players = self._require_bridge().players()
        except (BridgeError, OSError, KeyError, TypeError) as error:
            self._listener.on_log(f"could not reload players: {error}")
            return
        self._count_players(players)

    def _clear_pending(self) -> None:
        """清空待写计划和预览时记录的状态。"""
        self._pending_changes = ()
        self._pending_status = None

    def _require_bridge(self) -> Bridge:
        """返回当前桥；未启动时抛出 `BridgeError`。"""
        if self._bridge is None:
            raise BridgeError("the bridge is not running")
        return self._bridge

    def _emit_counts(self) -> None:
        """把球员总数和预计增长人数发给监听器。"""
        self._listener.on_counts(self._player_count, self._preview_count)

    def _close_bridge(self) -> None:
        """关闭桥、清空引用，并标记球员缓存失效。"""
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None
            self._players_loaded = False
