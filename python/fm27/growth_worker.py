"""持有游戏连接的线程：增长窗口的命令、事件和每月结算。

窗口发送 `Preview` / `UpdateSettings`；线程自行连接游戏，游戏未运行时重试。
连接成功后预览一次；每个新的游戏内月份到来时生成结算计划、执行写入并报告结果。
"""

from __future__ import annotations

import queue
import threading
import time
from dataclasses import dataclass

from fm27.bridge import Bridge, BridgeError
from fm27.growth import GrowthChange, Step, decide, month_key_of, plan_growth, settle
from fm27.settings import GrowthSettings

#: 监听器运行时检查游戏内日期的间隔。
POLL = 2.0

#: 找不到游戏时，等待多久再重试。
RECONNECT = 3.0


@dataclass(frozen=True)
class Preview:
    settings: GrowthSettings


@dataclass(frozen=True)
class UpdateSettings:
    settings: GrowthSettings


@dataclass(frozen=True)
class Stop:
    pass


Command = Preview | UpdateSettings | Stop


@dataclass(frozen=True)
class LogEvent:
    text: str


@dataclass(frozen=True)
class ConnectedEvent:
    ok: bool
    message: str


@dataclass(frozen=True)
class RunningEvent:
    running: bool


@dataclass(frozen=True)
class PlanView:
    """窗口显示的单个计划内容。"""

    date: str | None
    #: 受控球队列出的球员数量（每人只计一次）。
    considered: int
    changes: tuple[GrowthChange, ...]
    #: 这些变化是否已经写入：结算后为真，仅预览时为假。
    written: bool


@dataclass(frozen=True)
class PlanEvent:
    view: PlanView | None = None
    error: str | None = None


Event = LogEvent | ConnectedEvent | RunningEvent | PlanEvent


@dataclass
class _Watch:
    settings: GrowthSettings
    date: str
    last_month: int | None
    loads: int | None


class GrowthWorker:
    """增长窗口的后台线程；`events` 由界面轮询。"""

    def __init__(self, settings: GrowthSettings) -> None:
        self.settings = settings
        self.events: queue.Queue[Event] = queue.Queue()
        self._commands: queue.Queue[Command] = queue.Queue()
        self._thread = threading.Thread(target=self._run, name="fm27-growth", daemon=True)
        self._last_connect_error: str | None = None

    def start(self) -> None:
        self._thread.start()

    def send(self, command: Command) -> None:
        self._commands.put(command)

    def stop(self) -> None:
        self._commands.put(Stop())
        self._thread.join(timeout=4.0)

    # 以下是线程内部 -----------------------------------------------------

    def _run(self) -> None:
        bridge: Bridge | None = None
        watch: _Watch | None = None
        next_connect = 0.0
        last_plan_error: str | None = None
        last_start_error: str | None = None

        while True:
            now = time.monotonic()
            # 第一次循环就尝试连接；游戏未运行时按间隔重试。
            if bridge is None and now >= next_connect:
                bridge = self._connect()
                if bridge is not None:
                    # 唯一一次自动预览：启动时找到游戏后立即执行。
                    last_plan_error = self._preview(bridge, self.settings, last_plan_error)
                else:
                    next_connect = time.monotonic() + RECONNECT

            # 一旦有可监听的存档就自动开始监听；游戏停留在菜单时继续重试。
            if bridge is not None and watch is None:
                try:
                    watch = self._start(bridge, self.settings)
                except BridgeError as error:
                    bridge.close()
                    bridge = None
                    watch = None
                    next_connect = time.monotonic() + RECONNECT
                    self.events.put(RunningEvent(False))
                    self.events.put(LogEvent(f"Connection lost: {error}"))
                    last_start_error = None
                except ValueError as error:
                    message = str(error)
                    if last_start_error != message:
                        self.events.put(LogEvent(f"Waiting to watch: {message}."))
                    last_start_error = message
                else:
                    last_start_error = None
                    self.events.put(
                        LogEvent(f"Game date {watch.date}; watching. The next month will write CA.")
                    )
                    self.events.put(RunningEvent(True))

            try:
                command = self._commands.get(timeout=POLL)
            except queue.Empty:
                command = None

            if isinstance(command, Stop):
                if bridge is not None:
                    bridge.close()
                return
            if isinstance(command, Preview):
                self.settings = command.settings
                if bridge is not None:
                    last_plan_error = self._preview(bridge, command.settings, last_plan_error)
            elif isinstance(command, UpdateSettings):
                self.settings = command.settings
                if watch is not None:
                    watch.settings = command.settings

            if bridge is not None:
                try:
                    watch = self._tick(bridge, watch)
                except BridgeError as error:
                    # 游戏退出或读档切换后，桥会报错；关掉重连。
                    bridge.close()
                    bridge = None
                    watch = None
                    next_connect = time.monotonic() + RECONNECT
                    self.events.put(RunningEvent(False))
                    self.events.put(LogEvent(f"Connection lost: {error}"))
                    last_start_error = None

    def _connect(self) -> Bridge | None:
        try:
            bridge = Bridge.start()
            status = bridge.connect()
        except (BridgeError, OSError) as error:
            message = str(error)
            # 每隔几秒重试一次，不能把同一条失败日志刷屏。
            if self._last_connect_error != message:
                self.events.put(ConnectedEvent(False, message))
            self._last_connect_error = message
            return None
        self._last_connect_error = None
        lines = [f"In-game date: {status.game_date or 'not readable'}"]
        lines.append(
            "Saves loaded since the game started: "
            + ("not readable" if status.loads is None else str(status.loads))
        )
        try:
            club = bridge.human_club()
        except BridgeError as error:
            lines.append(f"Human manager club: {error}")
        else:
            lines.append(f"Human manager club UID: {club.uid}")
        self.events.put(ConnectedEvent(True, "\n".join(lines)))
        return bridge

    def _start(self, bridge: Bridge, settings: GrowthSettings) -> _Watch:
        settings.validate()
        status = bridge.status()
        if status.game_date is None:
            raise ValueError("cannot read the in-game date")
        if status.loads is None:
            raise ValueError("cannot read the save-load counter")
        key = month_key_of(status.game_date)
        if key is None:
            raise ValueError("cannot read the in-game date")
        return _Watch(
            settings=settings,
            date=status.game_date,
            last_month=key,
            loads=status.loads,
        )

    def _preview(
        self, bridge: Bridge, settings: GrowthSettings, last_error: str | None
    ) -> str | None:
        try:
            plan = plan_growth(bridge.players(), settings)
        except (BridgeError, ValueError) as error:
            message = str(error)
            # 重复的手动预览不能把同一条失败日志刷屏。
            if last_error != message:
                self.events.put(PlanEvent(error=message))
            return message
        self.events.put(
            PlanEvent(
                view=PlanView(
                    date=plan.date,
                    considered=plan.considered,
                    changes=plan.changes,
                    written=False,
                )
            )
        )
        return None

    def _tick(self, bridge: Bridge, watch: _Watch | None) -> _Watch | None:
        if watch is None:
            return None
        status = bridge.status()
        key = month_key_of(status.game_date)
        step = decide((watch.loads, status.loads), watch.last_month, key)
        if step is Step.IDLE:
            return watch
        if step is Step.REMEMBER:
            watch.last_month = key
            return watch
        if step is Step.RESET:
            watch.loads = status.loads
            if status.game_date is not None and key is not None:
                watch.last_month = key
                self.events.put(LogEvent(f"Save loaded at {status.game_date}; resetting state."))
            return watch

        # step is Step.SETTLE
        if status.game_date is None or key is None:
            return watch
        try:
            plan = plan_growth(bridge.players(), watch.settings)
        except (BridgeError, ValueError) as error:
            self.events.put(LogEvent(f"Cannot plan growth ({error}); retrying."))
            watch.last_month = key
            return watch

        count = len(plan.changes)
        try:
            written, failed = settle(bridge, plan)
        except (BridgeError, RuntimeError) as error:
            self.events.put(LogEvent(f"{status.game_date}: cannot write CA: {error}."))
            written_count = 0
            written_flag = False
        else:
            written_count = len(written)
            written_flag = True
            self.events.put(
                LogEvent(
                    f"{status.game_date}: {count} due to grow, "
                    f"{written_count} written, {len(failed)} failed."
                )
            )
            for line in failed[:5]:
                self.events.put(LogEvent(f"  {line}"))
            if len(failed) > 5:
                self.events.put(LogEvent(f"  ...and {len(failed) - 5} more failures."))
        self.events.put(
            PlanEvent(
                view=PlanView(
                    date=plan.date,
                    considered=plan.considered,
                    changes=plan.changes,
                    written=written_flag,
                )
            )
        )
        watch.last_month = key
        return watch
