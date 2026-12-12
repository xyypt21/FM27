"""桥会话：懒启动桥，读取状态和球员，按增长参数计算或写入计划。

`Session` 只管和桥打交道；月份判断和写入时机由 `controller.py` 决定。
"""

from __future__ import annotations

from collections.abc import Callable

from . import growth
from .client import Bridge
from .growth import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .records import CaChange, Player, Status, WriteResult


class Session:
    """一个延迟启动的桥，加上当前的 `delta` 和年龄档。

    第一次读取时才启动桥，所以网页端可以先起来再连接游戏。所有日志都通过
    构造时传入的回调发出。

    Attributes:
        _bridge: 当前桥进程；未启动时为 `None`。
        _growth: 当前的 `delta` 和四个年龄档，整块替换。
    """

    def __init__(
        self,
        log: Callable[[str], None],
        delta: int = DEFAULT_DELTA,
        ages: AbilityAges = DEFAULT_AGES,
    ) -> None:
        """创建会话，但不启动桥。

        Args:
            log: 接收日志的回调。
            delta: 每月增加的 CA。
            ages: 四个年龄档。
        """
        self._log = log
        self._bridge: Bridge | None = None
        self._growth: tuple[int, AbilityAges] = (delta, ages)
        self._log(
            "growth settings: "
            f"delta {delta}, ages {ages.seventy_age}/{ages.eighty_age}/"
            f"{ages.ninety_age}/{ages.growth_age}"
        )

    def update(self, delta: int, ages: AbilityAges) -> None:
        """更新增长参数，下一次 `preview` 或 `write` 生效。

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
        """读取当前球员。

        Returns:
            桥返回的球员。

        Raises:
            BridgeError: 桥启动或读取失败。
            OSError: 桥进程的管道读写失败。
        """
        return self._connect().players()

    def preview(self) -> tuple[CaChange, ...]:
        """按当前参数计算会增长的计划，不写入。

        Returns:
            会增长的球员；已达到上限的不出现。
        """
        delta, ages = self._growth
        return growth.plan(self.players(), delta, ages)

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
