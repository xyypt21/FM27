"""桥会话：懒启动桥，读取状态和球员，按增长参数计算或写入计划。

`Session` 只管和桥打交道；月份判断和写入时机由 `controller.py` 决定。
"""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass

from . import growth, lineup
from .client import Bridge
from .config import DEFAULT_AGES, DEFAULT_DELTA, DEFAULT_FORMATION, Formation
from .growth import Ages
from .lineup import BuyRow, LineupRow, SellRow
from .records import CaChange, Player, Status, WriteResult


@dataclass(frozen=True)
class Report:
    """一次轮询读到的状态和页面数据。

    Attributes:
        status: 本轮读到的游戏状态。
        changes: 本月的增长计划。
        lines: 阵容表行。
        buy_threshold: Buy 的 EPA 阈值。
        buys: Buy 的位置补强顺序。
        sells: 出售候选。
        players: 本轮读到的球员数。
    """

    status: Status
    changes: tuple[CaChange, ...]
    lines: tuple[LineupRow, ...]
    buy_threshold: int | None
    buys: tuple[BuyRow, ...]
    sells: tuple[SellRow, ...]
    players: int


class Session:
    """一个延迟启动的桥，加上当前的 `delta` 和年龄档。

    第一次读取时才启动桥，所以网页端可以先起来再连接游戏。所有日志都通过
    构造时传入的回调发出。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _delta: 每月增加的 CA。
        _ages: 四个年龄档。
        _formation: 当前阵型。
    """

    def __init__(
        self,
        log: Callable[[str], None],
        delta: int = DEFAULT_DELTA,
        ages: Ages = DEFAULT_AGES,
        formation: Formation = DEFAULT_FORMATION,
    ) -> None:
        """创建会话并记录初始设置，但不启动桥。

        Args:
            log: 接收日志的回调。
            delta: 每月增加的 CA。
            ages: 四个年龄档。
            formation: 位置和人数。
        """
        self._log = log
        self._bridge: Bridge | None = None
        self.update(delta, ages, formation)

    def update(
        self,
        delta: int,
        ages: Ages,
        formation: Formation = DEFAULT_FORMATION,
    ) -> None:
        """更新增长参数和阵型，下一次 `report` 或 `write` 生效。

        Args:
            delta: 每月增加的 CA。
            ages: 四个年龄档。
            formation: 位置和人数。
        """
        self._delta = delta
        self._ages = ages
        self._formation = formation
        growth_age, ninety_age, eighty_age, seventy_age = ages
        counts = ", ".join(
            f"{count} {position.upper()}"
            for position, count in formation
            if count
        )
        self._log(
            f"growth settings: delta {delta}, ages "
            f"{seventy_age}/{eighty_age}/{ninety_age}/{growth_age}, {counts}"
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
        return growth.rate(self._connect().players(), self._delta, self._ages)

    def report(self, status: Status) -> Report:
        """读取一次球员，返回状态、增长计划、阵容表和出售候选。

        每名球员的 forecast 只在 `players` 里算一次，计划、阵容和出售候选共用。

        Args:
            status: 本轮读到的游戏状态，原样放进结果。

        Returns:
            本轮的状态、增长计划、阵容位置行、出售候选和球员数。
        """
        players = self.players()
        rows = lineup.build(players, self._formation)
        buy_threshold, buys = lineup.buy(rows)
        return Report(
            status=status,
            changes=growth.plan(players, self._delta),
            lines=rows,
            buy_threshold=buy_threshold,
            buys=buys,
            sells=lineup.sell(players, rows, self._ages, buy_threshold),
            players=len(players),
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
