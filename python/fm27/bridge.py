"""启动 `fm27-bridge.exe`，按行发送 JSON 请求并解析响应。

`bridge.py` 是 `rust/src` 的 Python 客户端，不含任何 FM 读取逻辑。协议本身见
`rust/src/protocol.rs`：请求是一行一个 JSON 对象，响应用 `ok` 区分成功和失败。
桥进程启动时会自己以只读方式连接游戏，`write_ca` 时临时切换成读写，写完再切回
只读，所以 Python 侧没有单独的连接命令。

`Bridge` 的所有请求串行发送；调用方仍应单线程使用，不要在上一条响应返回前从另
一个线程发第二条。

同一时间只允许一个进程使用桥：`Bridge.start()` 会在 Windows 上占住一个命名互斥
量，第二个进程直接报错，直到前一个进程关闭桥或退出。`watch`、网页端和一次性命令
都受这个限制。
"""

from __future__ import annotations

import json
import subprocess
import sys
import threading
from collections.abc import Iterable
from contextlib import suppress
from pathlib import Path

from .model import CaChange, Player, Status, WriteResult

if sys.platform == "win32":
    import ctypes

    _kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    _kernel32.CreateMutexW.argtypes = (
        ctypes.c_void_p,
        ctypes.c_bool,
        ctypes.c_wchar_p,
    )
    _kernel32.CreateMutexW.restype = ctypes.c_void_p
    _kernel32.CloseHandle.argtypes = (ctypes.c_void_p,)

    _MUTEX_NAME = "Local\\fm27-bridge"
    _ERROR_ALREADY_EXISTS = 183

# 当前进程持有的桥锁；没有持有时为 `None`。
_lock_handle: int | None = None


class BridgeError(RuntimeError):
    """桥返回错误、进程退出、响应无法解析或已有其他实例时抛出。

    CLI 捕获它，写进日志并打印错误。
    """


def _lock_bridge() -> None:
    """占住跨进程的桥锁，防止同时运行多个桥。

    在 Windows 上创建一个命名互斥量并一直持有句柄；`ERROR_ALREADY_EXISTS`
    说明已经有进程持有同名互斥量。进程退出时系统自动释放。

    Raises:
        BridgeError: 当前进程或其他进程已经在使用桥。
    """
    global _lock_handle
    if _lock_handle is not None:
        raise BridgeError("the bridge is already running")
    if sys.platform != "win32":
        return
    handle = _kernel32.CreateMutexW(None, False, _MUTEX_NAME)
    if not handle:
        raise BridgeError("cannot create the single-instance lock")
    if ctypes.get_last_error() == _ERROR_ALREADY_EXISTS:
        _kernel32.CloseHandle(handle)
        raise BridgeError(
            "another fm27 process is already using the bridge; stop it first"
        )
    _lock_handle = handle


def _unlock_bridge() -> None:
    """释放当前进程持有的桥锁；没有持有时什么也不做。"""
    global _lock_handle
    if _lock_handle is None:
        return
    if sys.platform == "win32":
        _kernel32.CloseHandle(_lock_handle)
    _lock_handle = None


def default_bridge_path() -> Path:
    """返回桥可执行文件的默认路径。

    优先使用启动程序同目录的 `fm27-bridge.exe`，方便单独替换；然后是
    PyInstaller 打包时解压出的同目录，最后回退到仓库的
    `rust/target/debug/fm27-bridge.exe`。仓库位置按本文件向上两级计算，所以从
    任意工作目录启动都能找到构建产物。
    """
    local = Path(sys.argv[0]).resolve().parent / "fm27-bridge.exe"
    if local.is_file():
        return local
    bundle = getattr(sys, "_MEIPASS", None)
    if bundle is not None:
        bundled = Path(bundle) / "fm27-bridge.exe"
        if bundled.is_file():
            return bundled
    return (
        Path(__file__).resolve().parents[2]
        / "rust"
        / "target"
        / "debug"
        / "fm27-bridge.exe"
    )


class Bridge:
    """一个桥进程；所有请求串行发送。

    构造时只接管已经启动的进程；正常使用通过 `Bridge.start()`。内部锁保证同一
    时间只有一条请求，已经关闭后调用 `call` 会报错。
    """

    def __init__(
        self, process: subprocess.Popen[str], owns_lock: bool = False
    ) -> None:
        """接管一个已经启动的桥进程。

        Args:
            process: 标准输入输出已经接成文本管道的桥进程。
            owns_lock: 是否持有 `Bridge.start()` 获得的单实例锁；内部使用。
        """
        self._process = process
        self._owns_lock = owns_lock
        self._lock = threading.Lock()
        self._closed = False

    @classmethod
    def start(cls) -> Bridge:
        """按 `default_bridge_path()` 启动桥进程。

        Windows 上使用 `CREATE_NO_WINDOW`，避免弹出控制台窗口；标准输入输出都
        用 UTF-8 文本模式，`bufsize=1` 保证按行刷新。

        Returns:
            新的 `Bridge`。

        Raises:
            BridgeError: 可执行文件不存在，或已经有进程（包括当前进程）在使用桥。
        """
        path = default_bridge_path()
        if not path.is_file():
            raise BridgeError(
                f"bridge not found at {path}; run `cargo build` first"
            )
        _lock_bridge()
        try:
            process = subprocess.Popen(
                [str(path)],
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
                encoding="utf-8",
                bufsize=1,
                creationflags=subprocess.CREATE_NO_WINDOW,
            )
        except OSError:
            _unlock_bridge()
            raise
        return cls(process, owns_lock=True)

    def call(self, cmd: str, **fields: object) -> dict[str, object]:
        """发送一条命令，返回响应里的 `data` 对象。

        所有命令都经过这里：把 `{"cmd": cmd, **fields}` 序列化成一行写入标准
        输入，再读一行标准输出。只接受 `{"ok": true, "data": {...}}` 和
        `{"ok": false, "error": "..."}` 两种响应。

        Args:
            cmd: 命令名，例如 `"status"`、`"players"` 或 `"write_ca"`。
            **fields: 命令的其余字段，直接并入请求对象。

        Returns:
            响应里的 `data` 对象。

        Raises:
            BridgeError: 已经关闭、桥进程已退出、管道读写失败、读到空响应、
                响应不是合法 JSON，或 `ok`/`data` 的形状不对；桥返回
                `ok:false` 时抛出其中的错误文本。
        """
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
        """查询当前游戏日期和存档数。

        这不是探活：桥不会检查游戏进程是否还在。游戏在连接后退出时，桥仍可能
        返回旧的会话，日期和存档数变成 `None`。

        Returns:
            当前 `Status`。

        Raises:
            BridgeError: 命令失败或桥不可用。
        """
        return Status.from_raw(self.call("status"))

    def players(self) -> tuple[Player, ...]:
        """读取人类经理控制的所有球队的球员。

        Returns:
            按桥返回顺序排列的球员元组。

        Raises:
            BridgeError: 读取失败或桥不可用。
        """
        raw = self.call("players")
        return tuple(Player.from_raw(item) for item in raw["players"])

    def write_ca(self, changes: Iterable[CaChange]) -> WriteResult:
        """逐条写回计划。

        每条 `CaChange` 都会转成桥要求的完整球员对象加 `new_ca`：

        ```json
        {
          "player": {
            "uid": 1,
            "name": "A B",
            "address": 4096,
            "kind": 0,
            "age": 245,
            "current_ability": 100,
            "potential_ability": 120
          },
          "new_ca": 102
        }
        ```

        Args:
            changes: 要写入的计划。

        Returns:
            整批结果；单条失败放在 `WriteResult.failed` 里，不会抛异常。

        Raises:
            BridgeError: 协议层失败或桥不可用，例如响应形状不对。
        """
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
            written={item["uid"]: item["new_ca"] for item in raw["written"]},
            failed={item["uid"]: item["reason"] for item in raw["failed"]},
        )

    def close(self) -> None:
        """关闭标准输入并等待桥退出。

        最多等 2 秒；超时就 `kill()` 再等 2 秒，最后关闭标准输入输出。可以重复
        调用，第二次直接返回。
        """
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
            if self._owns_lock:
                _unlock_bridge()
