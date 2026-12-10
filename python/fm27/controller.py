"""桥会话、增长计划和月份监视；不依赖 tkinter。"""

from __future__ import annotations

from collections.abc import Iterable, Sequence
from pathlib import Path
from typing import Protocol

from . import boost
from .boost import AbilityAges
from .bridge import Bridge, BridgeError
from .model import Change, Observation, Player, Status, WriteResult
from .monitor import MonthAction, MonthError, compare

# 和原来的 fm27-month-ca 保持一致，轮询间隔写死 10 秒。
POLL_INTERVAL_MS = 10_000


class Listener(Protocol):
    """界面需要实现的数据回调。"""

    def on_status(self, status: Status | None) -> None: ...

    def on_counts(self, players: int, changes: int) -> None: ...

    def on_preview(self, changes: Sequence[Change], select: bool) -> None: ...

    def on_log(self, message: str) -> None: ...


def same_state(left: Status | None, right: Status | None) -> bool:
    """比较日期和存档计数；写权限和界面刷新不影响判断。"""
    if left is None or right is None:
        return False
    before = Observation.from_status(left)
    now = Observation.from_status(right)
    return before is not None and before == now


class Controller:
    """管理桥的启动与关闭、预览计划、自动写入和每月轮询。"""

    def __init__(
        self,
        executable: str | Path | None,
        listener: Listener,
    ) -> None:
        self._executable = executable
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
        self._delta = 1
        self._ages = AbilityAges(
            growth_age=24,
            ninety_age=22,
            eighty_age=20,
            seventy_age=18,
        )

    def settings(self) -> tuple[int, AbilityAges]:
        return self._delta, self._ages

    def apply_settings(self, delta: int, ages: AbilityAges) -> None:
        self._delta = delta
        self._ages = ages
        self._listener.on_log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def refresh(self) -> tuple[Player, ...]:
        """重新连接、读取球员并生成预览。"""
        self._ensure_bridge()
        status = self._refresh_status()
        players = self._load_players()
        changes = self._plan(status, players)
        self._listener.on_log(
            f"refreshed: {len(players)} players; {len(changes)} would gain CA; "
            f"date {status.game_date or 'unknown'}, loads {status.loads}"
        )
        return players

    def write_pending(self) -> WriteResult:
        """写入当前预览；游戏状态变化时丢弃计划。"""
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

        if not status.writable:
            status = bridge.connect(writable=True)
            self._listener.on_status(status)
            if not same_state(status, expected):
                self._clear_pending()
                raise RuntimeError(
                    "the game state changed while opening for writing; preview again"
                )

        result = bridge.write_ca(changes)
        if result.written:
            self._listener.on_log(f"wrote CA for {len(result.written)} players")
        if result.failed:
            self._clear_pending()
            reasons = "; ".join(
                f"{item.uid}: {item.reason}" for item in result.failed[:3]
            )
            raise RuntimeError(f"{len(result.failed)} writes failed: {reasons}")

        self._clear_pending()
        self._set_preview((), select=False)
        self._listener.on_log(f"wrote CA for {len(result.written)} players")
        self._load_players_quietly()
        return result

    def tick(self) -> None:
        """执行一次月份检查；错误写进日志，不抛给调用方。"""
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
        self._close_bridge()

    def _ensure_bridge(self) -> Bridge:
        if self._bridge is not None:
            return self._bridge
        bridge = Bridge.start(self._executable)
        try:
            status = bridge.connect(writable=False)
        except Exception:
            bridge.close()
            raise
        self._bridge = bridge
        self._players_loaded = False
        self._listener.on_status(status)
        self._listener.on_log("connected in read-only mode")
        return bridge

    def _refresh_status(self) -> Status:
        status = self._require_bridge().status()
        self._listener.on_status(status)
        return status

    def _load_players(self) -> tuple[Player, ...]:
        players = self._require_bridge().players()
        self._count_players(players)
        self._players_loaded = True
        return players

    def _count_players(self, players: Iterable[Player]) -> None:
        self._player_count = len(tuple(players))
        self._emit_counts()

    def _plan(
        self,
        status: Status,
        players: Iterable[Player] | None = None,
    ) -> tuple[Change, ...]:
        if players is None:
            players = self._require_bridge().players()
        changes = boost.plan(players, self._delta, self._ages)
        self._pending_changes = changes
        self._pending_status = status
        self._set_preview(changes, select=True)
        return changes

    def _set_preview(self, changes: Iterable[Change], select: bool) -> None:
        ordered = tuple(changes)
        self._preview_count = len(ordered)
        self._listener.on_preview(ordered, select)
        self._emit_counts()

    def _load_players_quietly(self) -> None:
        try:
            players = self._require_bridge().players()
        except (BridgeError, OSError, KeyError, TypeError) as error:
            self._listener.on_log(f"could not refresh players: {error}")
            return
        self._count_players(players)

    def _clear_pending(self) -> None:
        self._pending_changes = ()
        self._pending_status = None

    def _require_bridge(self) -> Bridge:
        if self._bridge is None:
            raise BridgeError("the game is not connected")
        return self._bridge

    def _emit_counts(self) -> None:
        self._listener.on_counts(self._player_count, self._preview_count)

    def _close_bridge(self) -> None:
        if self._bridge is not None:
            self._bridge.close()
            self._bridge = None
            self._players_loaded = False
