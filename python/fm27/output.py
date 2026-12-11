"""把桥返回的 `Status` 和 `Player` 转成终端文字。

这里只拼字符串，不启动桥，也不写标准输出。
"""

from __future__ import annotations

from collections.abc import Sequence

from .model import Player, Status
from .table import format_table


def _player_order(player: Player) -> tuple[int, str, int]:
    """按年龄、姓名和 UID 排序。"""
    return player.age, player.name.casefold(), player.uid


def status_text(status: Status) -> str:
    """把游戏日期和存档计数拼成两行。"""
    date = status.game_date or "waiting for the in-game date"
    loads = "unknown" if status.loads is None else str(status.loads)
    return f"Game date  {date}\nLoads      {loads}"


def players_text(players: Sequence[Player]) -> str:
    """把球员排成 UID、姓名、年龄、CA、PA 表格。"""
    ordered = sorted(players, key=_player_order)
    return format_table(
        ("UID", "Name", "Age", "CA", "PA"),
        (
            (
                str(player.uid),
                player.name,
                player.age_text,
                str(player.current_ability),
                str(player.potential_ability),
            )
            for player in ordered
        ),
        (True, False, True, True, True),
    )
