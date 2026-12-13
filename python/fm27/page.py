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

from .config import (
    ABILITY_MAX,
    ABILITY_MIN,
    AGE_MAX,
    AGE_MIN,
    FORMATION_TOTAL,
    POSITIONS,
    Config,
)
from .lineup import LineupRow, SellRow, buy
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

    快照包含本轮状态、Buy、Sell、增长预览、阵容和最近日志。只有后台线程更新：每次都整块替换
    `snapshot`，HTTP 线程只读引用，所以不需要锁。日志也只保存在快照里，不再
    单独维护一份。
    """

    def __init__(self, config: Config) -> None:
        """用配置创建快照，并保留最近日志。

        Args:
            config: 当前增长参数和阵型。
        """
        self.config = config
        self.snapshot: dict[str, object] = {
            "status": None,
            "buy_threshold": None,
            "buy": [],
            "sell": [],
            "preview": [],
            "lineup": [],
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

    def publish(
        self,
        status: Status,
        changes: tuple[CaChange, ...],
        lines: tuple[LineupRow, ...] = (),
        sells: tuple[SellRow, ...] = (),
    ) -> None:
        """用本轮状态、Buy、Sell、增长预览和阵容表替换快照。"""
        buy_threshold, buys = buy(lines)
        self.snapshot = {
            "status": {"game_date": status.game_date, "loads": status.loads},
            "buy_threshold": buy_threshold,
            "buy": [
                {"position": entry.position, "score": entry.score}
                for entry in buys
            ],
            "sell": [
                {
                    "name": entry.name,
                    "age": entry.age,
                    "positions": entry.positions,
                    "expected_ca": entry.expected_ca,
                    "expected_pa": entry.expected_pa,
                }
                for entry in sells
            ],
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
            "lineup": [
                {
                    "position": line.position,
                    "slot": line.slot,
                    "name": line.name,
                    "age": line.age,
                    "expected_ca": line.expected_ca,
                    "expected_pa": line.expected_pa,
                }
                for line in lines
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
        growth_age, ninety_age, eighty_age, seventy_age = config.ages
        counts = dict(config.formation)
        return _PAGE.substitute(
            style=_STYLE,
            date=escape(str(date)),
            loads=escape("unknown" if loads is None else str(loads)),
            logs=escape("\n".join(snapshot["logs"])),
            ability_min=ABILITY_MIN,
            ability_max=ABILITY_MAX,
            age_min=AGE_MIN,
            age_max=AGE_MAX,
            formation_total=FORMATION_TOTAL,
            delta=config.delta,
            seventy_age=seventy_age,
            eighty_age=eighty_age,
            ninety_age=ninety_age,
            growth_age=growth_age,
            **{position: counts.get(position, 0) for position in POSITIONS},
        )
