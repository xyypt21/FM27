"""桥会话：懒启动桥，读取状态和球员，按增长参数计算或写入计划。

`Session` 只管和桥打交道；月份判断和写入时机由 `controller.py` 决定。
"""

from __future__ import annotations

from collections.abc import Callable

from . import growth, lineup
from .client import Bridge
from .config import DEFAULT_AGES, DEFAULT_DELTA, DEFAULT_FORMATION, Formation
from .growth import Ages
from .lineup import LineupRow
from .records import CaChange, Player, Status, WriteResult


class Session:
    """一个延迟启动的桥，加上当前的 `delta` 和年龄档。

    第一次读取时才启动桥，所以网页端可以先起来再连接游戏。所有日志都通过
    构造时传入的回调发出。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _growth: 当前的 `delta` 和四个年龄档，整块替换。
        _formation: 当前阵型。
    """

    def __init__(
        self,
        log: Callable[[str], None],
        delta: int = DEFAULT_DELTA,
        ages: Ages = DEFAULT_AGES,
        formation: Formation = DEFAULT_FORMATION,
    ) -> None:
        """创建会话，但不启动桥。

        Args:
            log: 接收日志的回调。
            delta: 每月增加的 CA。
            ages: 四个年龄档。
            formation: 位置和人数。
        """
        self._log = log
        self._bridge: Bridge | None = None
        self._growth: tuple[int, Ages] = (delta, ages)
        self._formation = formation
        growth_age, ninety_age, eighty_age, seventy_age = ages
        self._log(
            f"growth settings: delta {delta}, ages "
            f"{seventy_age}/{eighty_age}/{ninety_age}/{growth_age}"
        )

    def update(
        self,
        delta: int,
        ages: Ages,
        formation: Formation = DEFAULT_FORMATION,
    ) -> None:
        """更新增长参数和阵型，下一次 `preview`、`report` 或 `write` 生效。

        Args:
            delta: 每月增加的 CA。
            ages: 四个年龄档。
            formation: 位置和人数。
        """
        self._growth = (delta, ages)
        self._formation = formation
        growth_age, ninety_age, eighty_age, seventy_age = ages
        self._log(
            f"growth settings updated: delta {delta}, ages "
            f"{seventy_age}/{eighty_age}/{ninety_age}/{growth_age}"
        )

    def status(self) -> Status:
        """读取当前游戏日期和存档数。

        Returns:
            当前 `Status`。

        Raises:
            BridgeError: 桥启动或读取失败。
            OSError: 桥进程的管道读写失败。
        """
        return self._connect().status()

    def players(self) -> tuple[Player, ...]:
        """读取当前球员，并按当前参数补上上限、EPA 和 ECA。

        Returns:
            带 `ceiling`、`expected_pa` 和 `expected_ca` 的球员。

        Raises:
            BridgeError: 桥启动或读取失败。
            OSError: 桥进程的管道读写失败。
        """
        delta, ages = self._growth
        return growth.rate(self._connect().players(), delta, ages)

    def preview(self) -> tuple[CaChange, ...]:
        """按当前参数计算会增长的计划，不写入。

        Returns:
            会增长的球员；已达到上限的不出现。
        """
        delta, _ = self._growth
        return growth.plan(self.players(), delta)

    def report(self) -> tuple[tuple[CaChange, ...], tuple[LineupRow, ...]]:
        """读取一次球员，同时返回增长计划和阵容表。

        每名球员的 forecast 只在 `players` 里算一次，计划和阵容表共用。

        Returns:
            增长计划和按阵型排好的位置行。
        """
        delta, _ = self._growth
        players = self.players()
        return (
            growth.plan(players, delta),
            lineup.build(players, self._formation),
        )

    def write(self, changes: tuple[CaChange, ...]) -> WriteResult:
        """把增长计划写回游戏。

        Args:
            changes: 要写入的计划。

        Returns:
            整批结果；单条失败放在 `WriteResult.failed` 里。
        """
        return self._connect().write_ca(changes)

    def _connect(self) -> Bridge:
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
