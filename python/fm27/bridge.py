"""启动 `fm27-bridge.exe`，按行发送 JSON 请求并解析响应。"""

from __future__ import annotations

import json
import subprocess
import sys
import threading
from collections.abc import Iterable
from contextlib import suppress
from pathlib import Path

from .model import Change, Failed, Player, Status, WriteResult, Written


class BridgeError(RuntimeError):
    """桥返回错误、进程退出或响应无法解析。"""


def default_bridge_path() -> Path:
    """优先使用程序同目录的桥，否则回退到仓库的 `target/debug`。"""
    if getattr(sys, "frozen", False):
        base = Path(sys.executable).resolve().parent
    else:
        base = Path(sys.argv[0]).resolve().parent
    local = base / "fm27-bridge.exe"
    if local.is_file():
        return local
    return Path(__file__).resolve().parents[2] / "target" / "debug" / "fm27-bridge.exe"


class Bridge:
    """一个桥进程；所有请求串行发送。"""

    def __init__(self, process: subprocess.Popen[str]) -> None:
        self._process = process
        self._lock = threading.Lock()
        self._closed = False

    @classmethod
    def start(cls) -> "Bridge":
        path = default_bridge_path()
        if not path.is_file():
            raise BridgeError(
                f"bridge not found at {path}; run `cargo build -p fm27-bridge` first"
            )
        creationflags = subprocess.CREATE_NO_WINDOW
        process = subprocess.Popen(
            [str(path)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
            creationflags=creationflags,
        )
        return cls(process)

    def call(self, cmd: str, **fields: object) -> dict[str, object]:
        """发送一条命令，返回响应里的 `data` 对象。"""
        with self._lock:
            if self._closed:
                raise BridgeError("the bridge is closed")

            request = json.dumps({"cmd": cmd, **fields}, ensure_ascii=False)
            try:
                self._process.stdin.write(request + "\n")
                self._process.stdin.flush()
                line = self._process.stdout.readline()
            except OSError as error:
                raise BridgeError(f"the bridge is not available: {error}") from error
            if not line:
                raise BridgeError("the bridge is not available")

            try:
                answer = json.loads(line)
            except json.JSONDecodeError:
                answer = None
            if not isinstance(answer, dict):
                raise BridgeError(
                    f"the bridge sent an unexpected response: {line.rstrip()}"
                )

            if answer.get("ok") is False:
                raise BridgeError(str(answer.get("error", "unknown bridge error")))
            data = answer.get("data") if answer.get("ok") is True else None
            if not isinstance(data, dict):
                raise BridgeError(
                    f"the bridge sent an unexpected response: {line.rstrip()}"
                )
            return data

    def status(self) -> Status:
        return Status.from_raw(self.call("status"))

    def players(self) -> tuple[Player, ...]:
        raw = self.call("players")
        return tuple(Player.from_raw(item) for item in raw["players"])

    def write_ca(self, changes: Iterable[Change]) -> WriteResult:
        """逐条写回计划；单条失败通过 `WriteResult.failed` 返回。"""
        payload = [
            {
                "player": {
                    "uid": change.uid,
                    "name": change.name,
                    "address": change.address,
                    "kind": change.kind,
                    "age": change.age,
                    "current_ability": change.current_ability,
                    "potential_ability": change.potential_ability,
                },
                "new_ca": change.new_ca,
            }
            for change in changes
        ]
        raw = self.call("write_ca", changes=payload)
        return WriteResult(
            written=tuple(
                Written(uid=item["uid"], new_ca=item["new_ca"])
                for item in raw["written"]
            ),
            failed=tuple(
                Failed(uid=item["uid"], reason=item["reason"])
                for item in raw["failed"]
            ),
        )

    def close(self) -> None:
        """关闭标准输入并等待桥退出；可重复调用。"""
        with self._lock:
            if self._closed:
                return
            self._closed = True
            process = self._process
            if process.poll() is None:
                if process.stdin is not None:
                    with suppress(OSError):
                        process.stdin.close()
                try:
                    process.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=2)
            for stream in (process.stdin, process.stdout):
                if stream is not None:
                    with suppress(OSError):
                        stream.close()
