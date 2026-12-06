"""根据出生日期和游戏内日期计算年龄（年 + 十分之一年）。"""

from __future__ import annotations

import calendar
import struct
from dataclasses import dataclass
from datetime import date


@dataclass(frozen=True)
class Ymd:
    """游戏保存的日历日期：年、月、日。"""

    year: int
    month: int
    day: int


def _f32(value: float) -> float:
    """按 f32 舍入，和 Rust 版的年龄精度保持一致。"""
    return struct.unpack("f", struct.pack("f", value))[0]


def _add_months(day: date, months: int) -> date:
    total = day.year * 12 + (day.month - 1) + months
    year, month = divmod(total, 12)
    month += 1
    day_of_month = min(day.day, calendar.monthrange(year, month)[1])
    return date(year, month, day_of_month)


def age_tenths_on(birth: Ymd, today: Ymd) -> float | None:
    """年龄（年 + 十分之一年）：已满的年数，加上上个生日以来的天数除以 365.25，
    截断到十分位。出生日期晚于游戏日期，或游戏无法表示该出生日期时返回 `None`。"""
    if not 1901 <= birth.year <= 2099:
        return None
    try:
        born = date(birth.year, birth.month, birth.day)
        now = date(today.year, today.month, today.day)
    except ValueError:
        return None
    if born > now:
        return None
    years = now.year - born.year
    if (now.month, now.day) < (born.month, born.day):
        years -= 1
    # 2 月 29 日出生的人，在平年按 2 月 28 日过生日；加月份时日期会被限制在当月最后一天。
    last_birthday = _add_months(born, years * 12)
    since = (now - last_birthday).days
    tenths = (float(years) + since / 365.25) * 10.0
    return _f32(_f32(float(int(tenths))) / 10.0)
