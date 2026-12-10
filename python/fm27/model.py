"""桥返回的只读数据；字段和 `src/bridge.rs` 的 JSON 一一对应。"""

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
    age: int
    current_ability: int
    potential_ability: int

    @classmethod
    def from_raw(cls, raw: dict) -> "Player":
        return cls(
            uid=raw["uid"],
            name=raw["name"],
            address=raw["address"],
            age=raw["age"],
            current_ability=raw["current_ability"],
            potential_ability=raw["potential_ability"],
        )

    @property
    def age_text(self) -> str:
        return format_age(self.age)


@dataclass(frozen=True)
class Change:
    uid: int
    name: str
    address: int
    age: int
    current_ability: int
    new_ca: int
    potential_ability: int

    @classmethod
    def from_raw(cls, raw: dict) -> "Change":
        return cls(
            uid=raw["uid"],
            name=raw["name"],
            address=raw["address"],
            age=raw["age"],
            current_ability=raw["current_ability"],
            new_ca=raw["new_ca"],
            potential_ability=raw["potential_ability"],
        )

    @property
    def age_text(self) -> str:
        return format_age(self.age)
