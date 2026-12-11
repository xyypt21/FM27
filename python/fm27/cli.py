"""命令行：读取状态、打印名单和持续监视。

`cli.py` 只负责参数解析、命令分发和一次性命令。表格在 `table.py`，状态和名单
文字在 `output.py`，月份监视循环在 `watch.py`，增长规则在 `boost.py`。

命令：

```text
python -m fm27 status
python -m fm27 players
python -m fm27 watch [增长参数]
```

不带子命令或使用 `--help` 时只打印帮助。
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence

from . import boost
from .boost import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges
from .bridge import Bridge, BridgeError
from .output import players_text, status_text
from .watch import run_watch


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
    print(status_text(status))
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
        status, players = bridge.status(), bridge.players()
    finally:
        bridge.close()
    print(status_text(status))
    print()
    print(players_text(players))
    return 0


def add_growth_options(parser: argparse.ArgumentParser) -> None:
    """给 `watch` 子命令加上增长参数。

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
        args: `watch` 的解析结果。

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
        带有 `status`、`players` 和 `watch` 子命令的解析器。
    """
    parser = argparse.ArgumentParser(
        prog="fm27",
        description="Read FM27 status and players, or watch months for CA growth.",
    )
    commands = parser.add_subparsers(dest="command", metavar="command")

    commands.add_parser("status", help="print the game date and save counter")
    commands.add_parser("players", help="print the human team players")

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
        return run_watch(delta, ages)
    except (BridgeError, OSError, ValueError) as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        return 130
