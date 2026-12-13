"""页面快照和渲染：把状态、预览和日志变成 `page.html`。

这里只负责浏览器看到的内容，不涉及 HTTP、线程或控制器。`web.py` 在每轮监视后
调用 `State.publish()` 更新快照，HTTP 线程再用 `State.render()` 生成页面。
基础样式来自同目录的 `pico.css`，页面布局在 `page.html` 里补齐。
"""

from __future__ import annotations

import time
from html import escape
from pathlib import Path
from string import Template

from .config import Config
from .records import CaChange, Status

# 页面只展示最近这些行日志。
LOG_LIMIT = 200

_HERE = Path(__file__).parent
_PAGE = Template((_HERE / "page.html").read_text(encoding="utf-8"))
_STYLE = (
    (_HERE / "pico.css")
    .read_text(encoding="utf-8")
    .removeprefix('@charset "UTF-8";')
)


class State:
    """页面读到的快照和当前增长参数。

    快照包含本轮状态、增长预览和最近日志。只有后台线程更新：每次都整块替换
    `snapshot`，HTTP 线程只读引用，所以不需要锁。日志也只保存在快照里，不再
    单独维护一份。
    """

    def __init__(self, config: Config) -> None:
        self.config = config
        self.snapshot: dict[str, object] = {
            "status": None,
            "preview": [],
            "logs": (),
        }

    def log(self, message: str) -> None:
        """打印带时间前缀的一行，并放进快照。"""
        line = f"{time.strftime('%H:%M:%S')}  {message}"
        print(line, flush=True)
        logs = self.snapshot["logs"]
        self.snapshot = {
            **self.snapshot,
            "logs": (*logs, line)[-LOG_LIMIT:],
        }

    def publish(self, status: Status, changes: tuple[CaChange, ...]) -> None:
        """用本轮状态和增长预览替换快照；预览按年龄从小到大排列。"""
        self.snapshot = {
            "status": {"game_date": status.game_date, "loads": status.loads},
            "preview": [
                {
                    "name": change.name,
                    "age": change.age_text,
                    "positions": change.positions,
                    "current_ability": change.current_ability,
                    "new_ca": change.new_ca,
                    "ceiling": change.ceiling,
                    "expected_pa": change.expected_pa,
                    "expected_ca": change.expected_ca,
                    "potential_ability": change.potential_ability,
                }
                for change in sorted(changes, key=lambda change: change.age)
            ],
            "logs": self.snapshot["logs"],
        }

    def render(self) -> str:
        """把当前快照和配置渲染成页面。"""
        snapshot = self.snapshot
        status = snapshot["status"] or {}
        date = status.get("game_date") or "unknown"
        loads = status.get("loads")
        config = self.config
        ages = config.ages
        return _PAGE.substitute(
            style=_STYLE,
            date=escape(str(date)),
            loads=escape("unknown" if loads is None else str(loads)),
            logs=escape("\n".join(snapshot["logs"])),
            delta=config.delta,
            seventy_age=ages.seventy_age,
            eighty_age=ages.eighty_age,
            ninety_age=ages.ninety_age,
            growth_age=ages.growth_age,
        )
