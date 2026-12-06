"""持有游戏连接的线程：阵容窗口的命令、事件和定时读取。

窗口发送 `Refresh` / `UpdateSettings`；线程自行连接游戏，游戏未运行时重试。
连接后每 30 秒读取一次；阵型或 ACA/APA 设置变化时直接重算，不重新读内存。
"""

from __future__ import annotations

import queue
import threading
import time
from dataclasses import dataclass

from fm27.bridge import Bridge, BridgeError
from fm27.settings import GrowthSettings
from fm27.squad_view import Read, SquadView, build_view, read_squad

#: 读取阵容的间隔。
REFRESH = 30.0

#: 找不到游戏时，等待多久再重试。
RECONNECT = 3.0

#: 线程醒来以连接、刷新或取命令的间隔。
TICK = 0.5


@dataclass(frozen=True)
class Refresh:
    pass


@dataclass(frozen=True)
class UpdateSettings:
    settings: GrowthSettings


@dataclass(frozen=True)
class Stop:
    pass


Command = Refresh | UpdateSettings | Stop


@dataclass(frozen=True)
class StatusEvent:
    text: str


@dataclass(frozen=True)
class ConnectedEvent:
    connected: bool


@dataclass(frozen=True)
class ReportEvent:
    view: SquadView | None = None
    error: str | None = None


Event = StatusEvent | ConnectedEvent | ReportEvent


class SquadWorker:
    """阵容窗口的后台线程；`events` 由界面轮询。"""

    def __init__(self, settings: GrowthSettings) -> None:
        self.settings = settings
        self.events: queue.Queue[Event] = queue.Queue()
        self._commands: queue.Queue[Command] = queue.Queue()
        self._thread = threading.Thread(target=self._run, name="fm27-squad", daemon=True)
        self._last_connect_error: str | None = None

    def start(self) -> None:
        self._thread.start()

    def send(self, command: Command) -> None:
        self._commands.put(command)

    def stop(self) -> None:
        self._commands.put(Stop())
        self._thread.join(timeout=4.0)

    def _run(self) -> None:
        bridge: Bridge | None = None
        read: Read | None = None
        next_connect = 0.0
        next_refresh = 0.0

        while True:
            now = time.monotonic()
            if bridge is None and now >= next_connect:
                bridge = self._connect()
                if bridge is not None:
                    next_refresh = 0.0
                else:
                    next_connect = time.monotonic() + RECONNECT

            if bridge is not None and time.monotonic() >= next_refresh:
                bridge, read = self._read_now(bridge, read)
                if bridge is None:
                    next_connect = time.monotonic() + RECONNECT
                next_refresh = time.monotonic() + REFRESH

            try:
                command = self._commands.get(timeout=TICK)
            except queue.Empty:
                command = None

            if isinstance(command, Stop):
                if bridge is not None:
                    bridge.close()
                return
            if isinstance(command, Refresh):
                if bridge is not None:
                    bridge, read = self._read_now(bridge, read)
                    if bridge is None:
                        next_connect = time.monotonic() + RECONNECT
                    next_refresh = time.monotonic() + REFRESH
            elif isinstance(command, UpdateSettings):
                self.settings = command.settings
                # 阵型变化不需要重新读取内存：球员还是同一批。
                if read is not None:
                    self._report(read)

            # 保持两次读取之间的等待较短，以便及时处理窗口自己的命令。
            if bridge is not None and time.monotonic() >= next_refresh:
                bridge, read = self._read_now(bridge, read)
                if bridge is None:
                    next_connect = time.monotonic() + RECONNECT
                next_refresh = time.monotonic() + REFRESH

    def _connect(self) -> Bridge | None:
        try:
            bridge = Bridge.start()
            bridge.connect()
        except (BridgeError, OSError) as error:
            message = str(error)
            # 每隔几秒重试一次，不能把同一条失败消息刷屏。
            if self._last_connect_error != message:
                self.events.put(ConnectedEvent(False))
                self.events.put(StatusEvent(message))
            self._last_connect_error = message
            return None
        self._last_connect_error = None
        self.events.put(ConnectedEvent(True))
        try:
            status = bridge.status()
            club = bridge.human_club()
        except BridgeError as error:
            self.events.put(StatusEvent(str(error)))
            return bridge
        lines = [f"Connected: in-game date {status.game_date or 'not readable (is a save loaded?)'}"]
        lines.append(f"Human manager club UID: {club.uid}")
        self.events.put(StatusEvent(" | ".join(lines)))
        return bridge

    def _read_now(self, bridge: Bridge, cache: Read | None) -> tuple[Bridge | None, Read | None]:
        try:
            read = read_squad(bridge)
        except BridgeError as error:
            self.events.put(ReportEvent(error=str(error)))
            bridge.close()
            return None, None
        self._report(read)
        return bridge, read

    def _report(self, read: Read) -> None:
        try:
            view = build_view(read, self.settings)
        except ValueError as error:
            self.events.put(ReportEvent(error=str(error)))
            return
        self.events.put(ReportEvent(view=view))
