"""`watch` 子命令：按固定间隔检查月份并自动写入 CA。

循环在这里，日志由 `controller.log` 打印，月份状态机在 `controller.py`，增长
规则在 `boost.py`。
"""

from __future__ import annotations

import sys
import time

from .boost import AbilityAges
from .controller import POLL_INTERVAL_MS, Controller, log


def run_watch(delta: int, ages: AbilityAges) -> int:
    """持续监视月份，月份前进时自动写入 CA。

    Args:
        delta: 每月增加的 CA。
        ages: 四个年龄档。

    Returns:
        进程退出码；按 `Ctrl+C` 停止时是 `0`。

    Raises:
        BridgeError: 桥启动、读取或写入失败。
    """
    controller = Controller(log, delta, ages)
    print(
        f"watching every {POLL_INTERVAL_MS // 1000} seconds; "
        "press Ctrl+C to stop",
        file=sys.stdout,
        flush=True,
    )
    try:
        while True:
            controller.tick()
            time.sleep(POLL_INTERVAL_MS / 1000)
    except KeyboardInterrupt:
        print(file=sys.stdout)
        log("stopped")
        return 0
