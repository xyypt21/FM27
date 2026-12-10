"""桥返回的数据、界面用的计划类型和写入结果。"""

from dataclasses import dataclass


def format_age(tenths: int) -> str:
    """把十分之一年格式化成一位小数。"""
    return f"{tenths // 10}.{tenths % 10}"


@dataclass(frozen=True)
class Status:
    connected: bool
    game_date: str | None
    loads: int | None
    writable: bool

    @classmethod
    def from_raw(cls, raw: dict) -> "Status":
        return cls(
            connected=bool(raw.get("connected")),
            game_date=raw.get("game_date"),
            loads=raw.get("loads"),
            writable=bool(raw.get("writable")),
        )


@dataclass(frozen=True)
class Player:
    uid: int
    name: str
    address: int
    kind: int | None
    age: int
    current_ability: int
    potential_ability: int

    @classmethod
    def from_raw(cls, raw: dict) -> "Player":
        return cls(
            uid=raw["uid"],
            name=raw["name"],
            address=raw["address"],
            kind=raw["kind"],
            age=raw["age"],
            current_ability=raw["current_ability"],
            potential_ability=raw["potential_ability"],
        )

    @property
    def age_text(self) -> str:
        return format_age(self.age)

    @property
    def kind_text(self) -> str:
        if self.kind is None:
            return "Unknown"
        return "Player/coach" if self.kind == 0xF8 else "Player"


@dataclass(frozen=True)
class Observation:
    """一次月份观察；`loads` 读不到时为 `None`。"""

    year: int
    month: int
    loads: int | None

    @classmethod
    def from_status(cls, status: Status) -> "Observation | None":
        if not status.connected or not status.game_date:
            return None
        try:
            year, month, _ = (int(part) for part in status.game_date.split("-"))
        except (TypeError, ValueError):
            return None
        return cls(year=year, month=month, loads=status.loads)

    def label(self) -> str:
        return f"{self.year:04}-{self.month:02}"

    def months_since(self, previous: "Observation") -> int:
        """距离 `previous` 过去了几个月；负数表示日期倒退。"""
        return (self.year - previous.year) * 12 + self.month - previous.month

    def load_changed(self, previous: "Observation") -> bool:
        """存档计数变化说明游戏读了存档或重启；任一次读不到时无法判断。"""
        return (
            previous.loads is not None
            and self.loads is not None
            and previous.loads != self.loads
        )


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


@dataclass(frozen=True)
class Change:
    uid: int
    name: str
    address: int
    kind: int | None
    age: int
    current_ability: int
    new_ca: int
    potential_ability: int
    ceiling: int

    @classmethod
    def from_raw(cls, raw: dict) -> "Change":
        return cls(
            uid=raw["uid"],
            name=raw["name"],
            address=raw["address"],
            kind=raw["kind"],
            age=raw["age"],
            current_ability=raw["current_ability"],
            new_ca=raw["new_ca"],
            potential_ability=raw["potential_ability"],
            ceiling=raw.get("ceiling", raw["potential_ability"]),
        )

    @property
    def age_text(self) -> str:
        return format_age(self.age)

