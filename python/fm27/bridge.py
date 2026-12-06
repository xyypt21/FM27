"""Python 侧对 fm27-bridge 的封装。

桥是一个独立的 Windows 进程（`fm27-bridge.exe`），从标准输入逐行读 JSON 请求，
向标准输出逐行写 JSON 响应。这里只负责启动它、发请求、把返回的字典转成数据类。
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Any

CREATE_NO_WINDOW = 0x08000000

#: 未指定可执行文件时，先看环境变量，再按程序旁边、包旁边、仓库 debug 构建的顺序查找。
REPOSITORY_BRIDGE = Path(__file__).resolve().parents[2] / "rust" / "target" / "debug" / "fm27-bridge.exe"


def _program_dir() -> Path:
    """当前程序所在的目录：源码运行时是入口脚本，打包后是 exe。"""
    entry = sys.argv[0] if sys.argv and sys.argv[0] else sys.executable
    try:
        return Path(entry).resolve().parent
    except OSError:
        return Path(sys.executable).resolve().parent


def default_bridge() -> Path:
    """按优先级找出 `fm27-bridge.exe`：程序旁边、解释器旁边、包旁边、仓库的 debug 构建。"""
    candidates = [
        _program_dir() / "fm27-bridge.exe",
        Path(sys.executable).resolve().parent / "fm27-bridge.exe",
        Path(__file__).resolve().parent / "fm27-bridge.exe",
        REPOSITORY_BRIDGE,
    ]
    seen: set[Path] = set()
    for candidate in candidates:
        if candidate in seen:
            continue
        seen.add(candidate)
        if candidate.is_file():
            return candidate
    return REPOSITORY_BRIDGE


class BridgeError(RuntimeError):
    """桥返回 ok=false，或者在应答前退出。"""


@dataclass(frozen=True)
class Club:
    uid: int
    address: int


@dataclass(frozen=True)
class Player:
    uid: int
    name: str
    date_of_birth: str | None
    current_ability: int
    potential_ability: int
    transfer_listed: bool
    loan_listed: bool
    positions: tuple[str, ...]
    team: int | None
    employer_team: int | None
    address: int
    shift: int


@dataclass(frozen=True)
class Squad:
    club: Club
    game_date: str | None
    teams: tuple[int, ...]
    players: tuple[Player, ...]


@dataclass(frozen=True)
class Move:
    uid: int
    name: str
    buyer_team: int
    seller_team: int
    move_day: str | None
    loan: bool
    player: Player


@dataclass(frozen=True)
class Status:
    connected: bool
    game_date: str | None = None
    loads: int | None = None
    writes_allowed: bool = False


@dataclass(frozen=True)
class CaChange:
    uid: int
    address: int
    shift: int
    ca: int
    new_ca: int


@dataclass(frozen=True)
class Written:
    uid: int
    new_ca: int


@dataclass(frozen=True)
class Failed:
    uid: int
    reason: str


@dataclass(frozen=True)
class WriteResult:
    written: tuple[Written, ...]
    failed: tuple[Failed, ...]


def _player(raw: dict[str, Any]) -> Player:
    return Player(
        uid=raw["uid"],
        name=raw["name"],
        date_of_birth=raw["date_of_birth"],
        current_ability=raw["current_ability"],
        potential_ability=raw["potential_ability"],
        transfer_listed=raw["transfer_listed"],
        loan_listed=raw["loan_listed"],
        positions=tuple(raw["positions"]),
        team=raw["team"],
        employer_team=raw["employer_team"],
        address=raw["address"],
        shift=raw["shift"],
    )


def _status(data: dict[str, Any]) -> Status:
    if not data.get("connected"):
        return Status(connected=False)
    return Status(
        connected=True,
        game_date=data["game_date"],
        loads=data["loads"],
        writes_allowed=data["writes_allowed"],
    )


class Bridge:
    """一个正在运行的桥进程；用完调用 `close()`，或作为上下文管理器使用。"""

    def __init__(self, executable: Path, process: subprocess.Popen[str]) -> None:
        self.executable = executable
        self._process = process

    @classmethod
    def start(cls, executable: str | os.PathLike[str] | None = None) -> Bridge:
        chosen = Path(executable or os.environ.get("FM27_BRIDGE") or default_bridge())
        if not chosen.is_file():
            raise BridgeError(f"fm27-bridge.exe was not found at {chosen}")
        flags = CREATE_NO_WINDOW if sys.platform == "win32" else 0
        process = subprocess.Popen(
            [str(chosen)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
            creationflags=flags,
        )
        return cls(chosen, process)

    def __enter__(self) -> Bridge:
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def _call(self, cmd: str, **fields: Any) -> Any:
        process = self._process
        if process.stdin is None or process.stdout is None:
            raise BridgeError("the bridge has no pipes")
        request = json.dumps({"cmd": cmd, **fields}, ensure_ascii=False)
        try:
            process.stdin.write(request + "\n")
            process.stdin.flush()
        except (BrokenPipeError, OSError) as error:
            raise BridgeError("the bridge exited; start it again") from error
        line = process.stdout.readline()
        if not line:
            code = process.poll()
            raise BridgeError(f"the bridge closed (exit code {code})")
        try:
            answer = json.loads(line)
        except json.JSONDecodeError as error:
            raise BridgeError(f"the bridge sent an invalid answer: {line.strip()}") from error
        if not answer.get("ok"):
            raise BridgeError(answer.get("error", "the bridge reported an error"))
        return answer.get("data")

    def connect(self) -> Status:
        return _status(self._call("connect"))

    def status(self) -> Status:
        return _status(self._call("status"))

    def human_club(self) -> Club:
        data = self._call("human_club")
        return Club(uid=data["uid"], address=data["address"])

    def players(self, include_linked: bool = True) -> Squad:
        data = self._call("players", include_linked=include_linked)
        return Squad(
            club=Club(uid=data["club"]["uid"], address=data["club"]["address"]),
            game_date=data["game_date"],
            teams=tuple(data["teams"]),
            players=tuple(_player(raw) for raw in data["players"]),
        )

    def agreed_moves(self) -> tuple[Move, ...]:
        data = self._call("agreed_moves")
        return tuple(
            Move(
                uid=raw["uid"],
                name=raw["name"],
                buyer_team=raw["buyer_team"],
                seller_team=raw["seller_team"],
                move_day=raw["move_day"],
                loan=raw["loan"],
                player=_player(raw["player"]),
            )
            for raw in data["moves"]
        )

    def write_ca(self, changes: list[CaChange]) -> WriteResult:
        data = self._call(
            "write_ca",
            changes=[
                {
                    "uid": change.uid,
                    "address": change.address,
                    "shift": change.shift,
                    "ca": change.ca,
                    "new_ca": change.new_ca,
                }
                for change in changes
            ],
        )
        return WriteResult(
            written=tuple(Written(uid=raw["uid"], new_ca=raw["new_ca"]) for raw in data["written"]),
            failed=tuple(Failed(uid=raw["uid"], reason=raw["reason"]) for raw in data["failed"]),
        )

    def close(self) -> None:
        if self._process.poll() is None:
            try:
                self._call("quit")
            except BridgeError:
                pass
            try:
                self._process.wait(timeout=2)
            except subprocess.TimeoutExpired:
                self._process.kill()
                self._process.wait()
