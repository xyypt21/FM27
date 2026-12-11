"""命令行入口：读取状态、打印名单、预览增长和持续监视。"""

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
    gap = " " * (width - _text_width(text))
    return gap + text if right else text + gap


def format_table(
    headers: Sequence[str],
    rows: Iterable[Sequence[str]],
    right: Sequence[bool],
) -> str:
    """用空格和短横线拼一个简单的等宽表格。"""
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
    return f"{number} {noun}" if number == 1 else f"{number} {noun}s"


def _player_order(player: Player) -> tuple[int, str, int]:
    return player.age, player.name.casefold(), player.uid


def print_status(status: Status, out: TextIO) -> None:
    date = status.game_date or "waiting for the in-game date"
    loads = "unknown" if status.loads is None else str(status.loads)
    print(f"Game date  {date}", file=out)
    print(f"Loads      {loads}", file=out)


def format_players(players: Sequence[Player]) -> str:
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
    return bridge.status(), bridge.players()


def run_status() -> int:
    bridge = Bridge.start()
    try:
        status = bridge.status()
    finally:
        bridge.close()
    print_status(status, sys.stdout)
    return 0


def run_players() -> int:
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
    """把控制器日志和计划写到标准输出。"""

    def __init__(self, out: TextIO) -> None:
        self._out = out

    def on_status(self, status: Status | None) -> None:
        pass

    def on_counts(self, players: int, changes: int) -> None:
        pass

    def on_preview(self, changes: Sequence[Change], select: bool) -> None:
        if not select or not changes:
            return
        print(format_changes(changes), file=self._out, flush=True)
        print(
            f"{len(changes)} would gain CA",
            file=self._out,
            flush=True,
        )

    def on_log(self, message: str) -> None:
        stamp = time.strftime("%H:%M:%S")
        print(f"{stamp}  {message}", file=self._out, flush=True)


def run_watch(delta: int, ages: AbilityAges) -> int:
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
    ages = AbilityAges(
        growth_age=args.growth_age,
        ninety_age=args.ninety_age,
        eighty_age=args.eighty_age,
        seventy_age=args.seventy_age,
    )
    boost.validate_boost(args.delta, ages)
    return args.delta, ages


def build_parser() -> argparse.ArgumentParser:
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

    commands.add_parser("ui", help="open the Tkinter window")
    return parser


def main(argv: Sequence[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.command is None or args.command == "ui":
        from .app import main as app_main

        app_main()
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
