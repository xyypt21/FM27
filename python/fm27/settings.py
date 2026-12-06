"""增长设置：分档年龄上限、一次结算增加多少 CA，以及设置文件的读写。

读取只为兼容 Rust 版写入的 `settings.toml`；格式错误时重置为默认值。
"""

from __future__ import annotations

import math
import os
import tomllib
from dataclasses import dataclass, field, replace
from pathlib import Path

from fm27.date import _f32

DEFAULT_FORMATION = "GK 1, DC 3, MC 2, AML 1, AMR 1, ST 1, WBL 1, WBR 1"


@dataclass
class CapRule:
    """分档年龄上限：每档年龄是所在档的最后一年，再多十分之一年就进入下一档。"""

    age70: int = 18
    age80: int = 20
    age90: int = 22


@dataclass
class GrowthSettings:
    monthly_gain: int = 2
    max_age: int = 23
    apa_shortfall_years: float = 2.0
    aca_growth_years: float = 0.5
    cap: CapRule = field(default_factory=CapRule)
    sell_age: int | None = None
    formation: str = DEFAULT_FORMATION

    def __post_init__(self) -> None:
        # Rust 里这两个字段是 f32；在这里统一舍入，比较和写盘才和 Rust 一致。
        self.apa_shortfall_years = _f32(float(self.apa_shortfall_years))
        self.aca_growth_years = _f32(float(self.aca_growth_years))

    def sell_age_or_default(self) -> float:
        """弱球员出售规则的年龄分界：设置了 `sell_age` 就用它，否则用 `max_age - apa_shortfall_years`。"""
        if self.sell_age is not None:
            return float(self.sell_age)
        return _f32(_f32(float(self.max_age)) - _f32(self.apa_shortfall_years))

    def validate(self) -> None:
        if self.monthly_gain <= 0:
            raise ValueError("monthly_gain must be a positive integer")
        cap = self.cap
        if not (cap.age70 < cap.age80 < cap.age90):
            raise ValueError("cap must have age70 < age80 < age90")
        for name, years in (
            ("apa_shortfall_years", self.apa_shortfall_years),
            ("aca_growth_years", self.aca_growth_years),
        ):
            if not math.isfinite(years) or years <= 0.0:
                raise ValueError(f"{name} must be a positive number")

    def with_changes(self, **changes: object) -> GrowthSettings:
        return replace(self, **changes)


def _round_half_up(value: float) -> int:
    """Rust 的 `f64::round()`： .5 远离 0，而 Python 的 round 是银行家舍入。"""
    return math.floor(value + 0.5)


def month_key(year: int, month: int) -> int:
    return year * 12 + month


def growth_cap(age: float, pa: int, cap: CapRule) -> int:
    if age <= cap.age70:
        ratio = 0.7
    elif age <= cap.age80:
        ratio = 0.8
    elif age <= cap.age90:
        ratio = 0.9
    else:
        ratio = 1.0
    value = _round_half_up(pa * ratio)
    return min(max(value, 0), pa)


def growth_target(ca: int, pa: int, age: float, settings: GrowthSettings) -> int | None:
    """一次结算后的 CA；不增长时返回 `None`。"""
    if not 1 <= ca <= 200 or pa <= 0 or pa > 200:
        return None
    if ca > pa or age >= float(settings.max_age):
        return None
    cap = growth_cap(age, pa, settings.cap)
    new_ca = ca + settings.monthly_gain
    return new_ca if new_ca <= cap else None


def settings_path() -> Path:
    appdata = os.environ.get("APPDATA")
    if appdata:
        return Path(appdata) / "fm27-growth" / "settings.toml"
    return Path("fm27-growth-settings.toml")


def _number(value: float) -> str:
    """和 Rust 的 f32 Display 一样，整数不带 `.0`。"""
    if value.is_integer():
        return f"{value:.0f}"
    return repr(value)


def _float_text(value: float) -> str:
    """TOML 的浮点数必须有小数点，否则会被读成整数。"""
    text = repr(float(value))
    if "." not in text and "e" not in text and "E" not in text:
        text += ".0"
    return text


def _integer(table: dict[str, object], key: str, default: int) -> int:
    value = table.get(key, default)
    if not isinstance(value, int) or isinstance(value, bool):
        raise ValueError(f"{key} must be an integer")
    return value


def _real(table: dict[str, object], key: str, default: float) -> float:
    value = table.get(key, default)
    if not isinstance(value, (int, float)) or isinstance(value, bool):
        raise ValueError(f"{key} must be a number")
    return float(value)


def _from_table(table: dict[str, object]) -> GrowthSettings:
    # 延迟导入，避免 settings 与 squad 互相导入。
    from fm27.squad import counts_from_map, formation_text

    default = GrowthSettings()
    cap_table = table.get("cap", {})
    if not isinstance(cap_table, dict):
        raise ValueError("cap must be a table")
    cap = CapRule(
        age70=_integer(cap_table, "age70", default.cap.age70),
        age80=_integer(cap_table, "age80", default.cap.age80),
        age90=_integer(cap_table, "age90", default.cap.age90),
    )
    sell_age = table.get("sell_age")
    if sell_age is not None and (not isinstance(sell_age, int) or isinstance(sell_age, bool)):
        raise ValueError("sell_age must be an integer")
    formation_table = table.get("formation")
    if formation_table is None:
        formation = default.formation
    elif isinstance(formation_table, dict):
        formation = formation_text(counts_from_map(formation_table.items()))
    else:
        raise ValueError("formation must be a table")
    return GrowthSettings(
        monthly_gain=_integer(table, "monthly_gain", default.monthly_gain),
        max_age=_integer(table, "max_age", default.max_age),
        apa_shortfall_years=_f32(_real(table, "apa_shortfall_years", default.apa_shortfall_years)),
        aca_growth_years=_f32(_real(table, "aca_growth_years", default.aca_growth_years)),
        cap=cap,
        sell_age=sell_age,
        formation=formation,
    )


def from_toml(text: str) -> GrowthSettings:
    """解析设置；类型不对或阵型无效时抛 `ValueError`。"""
    return _from_table(tomllib.loads(text))


def to_toml(settings: GrowthSettings) -> str:
    """写成和 Rust 版相同的字段；`[formation]` 包含全部 15 个位置，按字母顺序。"""
    from fm27.squad import parse_formation, position_counts

    counts = dict(position_counts(parse_formation(settings.formation)))
    lines = [
        f"monthly_gain = {settings.monthly_gain}",
        f"max_age = {settings.max_age}",
        f"apa_shortfall_years = {_float_text(settings.apa_shortfall_years)}",
        f"aca_growth_years = {_float_text(settings.aca_growth_years)}",
    ]
    if settings.sell_age is not None:
        lines.append(f"sell_age = {settings.sell_age}")
    lines += [
        "",
        "[cap]",
        f"age70 = {settings.cap.age70}",
        f"age80 = {settings.cap.age80}",
        f"age90 = {settings.cap.age90}",
        "",
        "[formation]",
    ]
    lines += [f"{position} = {count}" for position, count in sorted(counts.items())]
    return "\n".join(lines) + "\n"


def load_settings() -> GrowthSettings:
    """读取磁盘上的设置；文件缺失时用默认值，坏文件重置为默认值并写回。"""
    path = settings_path()
    try:
        text = path.read_text(encoding="utf-8")
    except OSError:
        return GrowthSettings()
    try:
        return from_toml(text)
    except (tomllib.TOMLDecodeError, ValueError):
        settings = GrowthSettings()
        save_settings(settings)
        return settings


def save_settings(settings: GrowthSettings) -> None:
    path = settings_path()
    try:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(to_toml(settings), encoding="utf-8")
    except OSError:
        pass


def update_settings(edit) -> GrowthSettings:
    """读取、修改、写回；两个窗口共用一个文件，只改自己负责的字段。"""
    settings = load_settings()
    edit(settings)
    save_settings(settings)
    return settings
