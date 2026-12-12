"""把桥返回的 `Status` 转成终端文字。

这里只拼字符串，不启动桥，也不写标准输出。
"""

from __future__ import annotations

from .model import Status


def status_text(status: Status) -> str:
    """把游戏日期和存档计数拼成两行。"""
    date = status.game_date or "waiting for the in-game date"
    loads = "unknown" if status.loads is None else str(status.loads)
    return f"Game date  {date}\nLoads      {loads}"
