"""命令行：读取状态、打印名单、预览增长和持续监视。

`cli.py` 是 Python 端唯一的入口，负责参数解析、读取桥数据、打印表格和运行月份
监视。增长规则在 `boost.py`，月份状态机在 `controller.py`，命令行不复制业务
逻辑。

命令：

```text
python -m fm27 status
python -m fm27 players
python -m fm27 preview [增长参数]
python -m fm27 watch [增长参数]
```

不带子命令或使用 `--help` 时只打印帮助。`status` 和 `players` 只读一次；
`preview` 只打印计划；`watch` 每 10 秒调用一次 `Controller.tick`，月份前进时
自动写入。
"""

from __future__ import annotations

import argparse
import sys
import time
import unicodedata
from collections.abc import Iterable, Sequence
from typing import TextIO

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge, BridgeError
from .controller import POLL_INTERVAL_MS, Controller
from .model import Change, Player, Status


def _text_width(text: str) -> int:
    """按终端显示宽度计算文字长度，中文按两列。"""
    width = 0
    for character in text:
        if unicodedata.combining(character):
            continue
        width += 2 if unicodedata.east_asian_width(character) in "WF" else 1
    return width


def _pad(text: str, width: int, right: bool) -> str:
    """在文字左侧或右侧补空格到指定显示宽度。"""
    gap = " " * (width - _text_width(text))
    return gap + text if right else text + gap


def format_table(
    headers: Sequence[str],
    rows: Iterable[Sequence[str]],
    right: Sequence[bool],
) -> str:
    """用空格和短横线拼一个简单的等宽表格。

    Args:
        headers: 表头文字。
        rows: 每一行的单元格。
        right: 每一列是否右对齐；长度必须和表头一致。

    Returns:
        多行字符串，列之间用两个空格分隔。
    """
    body = [tuple(row) for row in rows]
    widths = [
        max(_text_width(header), *(_text_width(row[index]) for row in body))
        for index, header in enumerate(headers)
    ]
    lines = [
        "  ".join(
            _pad(value, widths[index], right[index]).rstrip()
            for index, value in enumerate(headers)
        ),
        "  ".join("-" * width for width in widths),
    ]
    lines.extend(
        "  ".join(
            _pad(value, widths[index], right[index]).rstrip()
            for index, value in enumerate(row)
        )
        for row in body
    )
    return "\n".join(lines)


def _count(number: int, noun: str) -> str:
    """按单复数拼数量，例如 `1 player`、`2 players`。"""
    return f"{number} {noun}" if number == 1 else f"{number} {noun}s"


def _player_order(player: Player) -> tuple[int, str, int]:
    """按年龄、姓名和 UID 排序。"""
    return player.age, player.name.casefold(), player.uid


def print_status(status: Status, out: TextIO) -> None:
    """把游戏日期和存档计数写到 `out`。

    Args:
        status: 桥返回的状态。
        out: 输出目标。
    """
    date = status.game_date or "waiting for the in-game date"
    loads = "unknown" if status.loads is None else str(status.loads)
    print(f"Game date  {date}", file=out)
    print(f"Loads      {loads}", file=out)


def format_players(players: Sequence[Player]) -> str:
    """把球员排成 UID、姓名、年龄、CA、PA 表格。

    Args:
        players: 要显示的所有球员。

    Returns:
        按年龄、姓名、UID 排序后的表格。
    """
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


def format_changes(changes: Sequence[Change]) -> str:
    """把增长计划排成表格，包含 CA 上限和预计新 CA。

    Args:
        changes: 要显示的计划。

    Returns:
        按年龄、姓名、UID 排序后的表格。
    """
    ordered = sorted(changes, key=_player_order)
    return format_table(
        ("UID", "Name", "Age", "CA", "CA limit", "New CA", "PA"),
        (
            (
                str(change.uid),
                change.name,
                change.age_text,
                str(change.current_ability),
                str(change.ceiling),
                str(change.new_ca),
                str(change.potential_ability),
            )
            for change in ordered
        ),
        (True, False, True, True, True, True, True),
    )


def _read_players(bridge: Bridge) -> tuple[Status, tuple[Player, ...]]:
    """一次读取状态和球员。"""
    return bridge.status(), bridge.players()


def run_status() -> int:
    """启动桥、打印一次状态并关闭。

    Returns:
        进程退出码，正常时是 `0`。

    Raises:
        BridgeError: 桥启动或读取失败。
    """
    bridge = Bridge.start()
    try:
        status = bridge.status()
    finally:
        bridge.close()
    print_status(status, sys.stdout)
    return 0


def run_players() -> int:
    """启动桥、打印一次球员名单并关闭。

    Returns:
        进程退出码，正常时是 `0`。

    Raises:
        BridgeError: 桥启动或读取失败。
    """
    bridge = Bridge.start()
    try:
        status, players = _read_players(bridge)
    finally:
        bridge.close()
    print_status(status, sys.stdout)
    print(file=sys.stdout)
    print(format_players(players), file=sys.stdout)
    return 0


def run_preview(delta: int, ages: AbilityAges) -> int:
    """读取球员、计算增长计划并打印，不写入。

    Args:
        delta: 每月增加的 CA。
        ages: 四个年龄档。

    Returns:
        进程退出码，正常时是 `0`。

    Raises:
        BridgeError: 桥启动或读取失败。
        ValueError: `delta` 或年龄档不合法。
    """
    bridge = Bridge.start()
    try:
        status, players = _read_players(bridge)
    finally:
        bridge.close()

    changes = boost.plan(players, delta, ages)
    print_status(status, sys.stdout)
    print(file=sys.stdout)
    if changes:
        print(format_changes(changes), file=sys.stdout)
    else:
        print("no players would gain CA", file=sys.stdout)
    print(file=sys.stdout)
    print(
        f"{_count(len(players), 'player')}; "
        f"{len(changes)} would gain CA",
        file=sys.stdout,
    )
    return 0


class WatchListener:
    """把控制器日志和计划写到标准输出。

    `watch` 只需要显示非空计划、日志和人数变化，状态和人数本身不打印。
    """

    def __init__(self, out: TextIO) -> None:
        """保存输出目标。

        Args:
            out: 日志和计划写到哪里。
        """
        self._out = out

    def on_status(self, status: Status | None) -> None:
        """忽略状态；`watch` 通过日志显示进度。"""

    def on_counts(self, players: int, changes: int) -> None:
        """忽略人数；`watch` 通过日志显示进度。"""

    def on_preview(self, changes: Sequence[Change], select: bool) -> None:
        """打印非空计划。

        Args:
            changes: 控制器生成的计划。
            select: 为假时表示计划只是被清空，不打印。
        """
        if not select or not changes:
            return
        print(format_changes(changes), file=self._out, flush=True)
        print(
            f"{len(changes)} would gain CA",
            file=self._out,
            flush=True,
        )

    def on_log(self, message: str) -> None:
        """带 `HH:MM:SS` 前缀打印一条日志。"""
        stamp = time.strftime("%H:%M:%S")
        print(f"{stamp}  {message}", file=self._out, flush=True)


def run_watch(delta: int, ages: AbilityAges) -> int:
    """持续监视月份，月份前进时自动写入 CA。

    Args:
        delta: 每月增加的 CA。
        ages: 四个年龄档。

    Returns:
        进程退出码；按 `Ctrl+C` 停止时是 `0`。
    """
    listener = WatchListener(sys.stdout)
    controller = Controller(listener)
    controller.apply_settings(delta, ages)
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
        listener.on_log("stopped")
        return 0
    finally:
        controller.close()


def add_growth_options(parser: argparse.ArgumentParser) -> None:
    """给 `preview` 或 `watch` 子命令加上增长参数。

    Args:
        parser: 子命令的解析器。
    """
    parser.add_argument(
        "--delta",
        type=int,
        default=DEFAULT_DELTA,
        metavar="N",
        help=f"CA added per month (default {DEFAULT_DELTA})",
    )
    parser.add_argument(
        "--growth-age",
        type=int,
        default=DEFAULT_AGES.growth_age,
        metavar="N",
        help=f"oldest age that can grow (default {DEFAULT_AGES.growth_age})",
    )
    parser.add_argument(
        "--ninety-age",
        type=int,
        default=DEFAULT_AGES.ninety_age,
        metavar="N",
        help=f"90%% CA limit up to this age (default {DEFAULT_AGES.ninety_age})",
    )
    parser.add_argument(
        "--eighty-age",
        type=int,
        default=DEFAULT_AGES.eighty_age,
        metavar="N",
        help=f"80%% CA limit up to this age (default {DEFAULT_AGES.eighty_age})",
    )
    parser.add_argument(
        "--seventy-age",
        type=int,
        default=DEFAULT_AGES.seventy_age,
        metavar="N",
        help=f"70%% CA limit up to this age (default {DEFAULT_AGES.seventy_age})",
    )


def settings_from(args: argparse.Namespace) -> tuple[int, AbilityAges]:
    """从命令行参数构造并校验增长设置。

    Args:
        args: `preview` 或 `watch` 的解析结果。

    Returns:
        `(delta, ages)`，和 `boost.plan` 的输入一致。

    Raises:
        ValueError: 参数不合法，规则同 `boost.validate_boost`。
    """
    ages = AbilityAges(
        growth_age=args.growth_age,
        ninety_age=args.ninety_age,
        eighty_age=args.eighty_age,
        seventy_age=args.seventy_age,
    )
    boost.validate_boost(args.delta, ages)
    return args.delta, ages


def build_parser() -> argparse.ArgumentParser:
    """构造 `fm27` 的 argparse 解析器。

    Returns:
        带有 `status`、`players`、`preview` 和 `watch` 子命令的解析器。
    """
    parser = argparse.ArgumentParser(
        prog="fm27",
        description="Read FM27 status and players, preview CA growth, or watch months.",
    )
    commands = parser.add_subparsers(dest="command", metavar="command")

    commands.add_parser("status", help="print the game date and save counter")
    commands.add_parser("players", help="print the human team players")

    preview = commands.add_parser("preview", help="print the next CA growth plan")
    add_growth_options(preview)

    watch = commands.add_parser("watch", help="write CA when the month advances")
    add_growth_options(watch)

    return parser


def main(argv: Sequence[str] | None = None) -> int:
    """解析参数并执行子命令。

    Args:
        argv: 参数列表；`None` 时使用 `sys.argv[1:]`。

    Returns:
        进程退出码。桥错误、游戏未运行、响应错误或增长参数不合法时返回 `1`；
        按 `Ctrl+C` 中断时返回 `130`。
    """
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command is None:
        parser.print_help()
        return 0

    try:
        if args.command == "status":
            return run_status()
        if args.command == "players":
            return run_players()

        delta, ages = settings_from(args)
        if args.command == "preview":
            return run_preview(delta, ages)
        return run_watch(delta, ages)
    except (BridgeError, OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        return 130
