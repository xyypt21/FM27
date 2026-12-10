"""启动 `fm27-bridge.exe`，按行发送 JSON 请求并解析响应。"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import threading
from collections.abc import Iterable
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

    def __init__(self, process: subprocess.Popen[str], executable: Path) -> None:
        self._process = process
        self._executable = executable
        self._lock = threading.Lock()
        self._closed = False

    @classmethod
    def start(cls, executable: str | Path | None = None) -> "Bridge":
        path = Path(executable).expanduser() if executable else default_bridge_path()
        if not path.is_file():
            raise BridgeError(
                f"bridge not found at {path}; run `cargo build -p fm27-bridge` first"
            )
        creationflags = subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0
        process = subprocess.Popen(
            [str(path)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
            creationflags=creationflags,
        )
        return cls(process, path)

    @property
    def executable(self) -> Path:
        return self._executable

    def call(self, cmd: str, **fields: object) -> object:
        """发送一条命令，返回响应里的 `data`。"""
        with self._lock:
            if self._closed:
                raise BridgeError("the bridge is closed")
            process = self._process
            if process.poll() is not None:
                raise BridgeError("the bridge process has exited")

            request = json.dumps({"cmd": cmd, **fields}, ensure_ascii=False)
            try:
                assert process.stdin is not None
                assert process.stdout is not None
                process.stdin.write(request + "\n")
                process.stdin.flush()
                line = process.stdout.readline()
            except OSError as error:
                raise BridgeError(f"could not talk to the bridge: {error}") from error

            if not line:
                raise BridgeError("the bridge closed the connection")
            try:
                answer = json.loads(line)
            except json.JSONDecodeError as error:
                raise BridgeError(f"invalid bridge response: {line.rstrip()}") from error
            if not isinstance(answer, dict) or "ok" not in answer:
                raise BridgeError(f"unexpected bridge response: {answer!r}")
            if not answer["ok"]:
                raise BridgeError(str(answer.get("error", "unknown bridge error")))
            return answer.get("data")

    def connect(self, writable: bool = False) -> Status:
        """建立会话；预览阶段固定用只读。"""
        raw = self.call("connect", writable=writable)
        if not isinstance(raw, dict):
            raise BridgeError(f"unexpected connect response: {raw!r}")
        return Status.from_raw(raw)

    def status(self) -> Status:
        raw = self.call("status")
        if not isinstance(raw, dict):
            raise BridgeError(f"unexpected status response: {raw!r}")
        return Status.from_raw(raw)

    def players(self) -> tuple[Player, ...]:
        raw = self.call("players")
        if not isinstance(raw, dict):
            raise BridgeError(f"unexpected players response: {raw!r}")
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
        if not isinstance(raw, dict):
            raise BridgeError(f"unexpected write_ca response: {raw!r}")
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
        """请求桥退出，超时后强制结束。可重复调用。"""
        with self._lock:
            if self._closed:
                return
            self._closed = True
            process = self._process
            if process.poll() is None:
                try:
                    assert process.stdin is not None
                    process.stdin.write('{"cmd":"quit"}\n')
                    process.stdin.flush()
                except OSError:
                    pass
                try:
                    process.wait(timeout=2)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=2)
            for stream in (process.stdin, process.stdout):
                if stream is not None:
                    try:
                        stream.close()
                    except OSError:
                        pass
