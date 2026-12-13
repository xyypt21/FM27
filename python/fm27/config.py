"""增长参数和阵型的配置文件与校验。

配置文件是一个 JSON 对象，包含 `delta`、四个年龄档和 `formation`。打包后文件
在 exe 旁边，从源码运行时在 `python/fm27.json`。文件不存在或内容不合法时使用
默认值，只有网页端保存时才写入。
"""

from __future__ import annotations

import json
import sys
from dataclasses import dataclass
from pathlib import Path

from .growth import Ages

Formation = tuple[tuple[str, int], ...]

FORMATION_TOTAL = 11

# 配置缺失或损坏时使用的默认值。
DEFAULT_DELTA = 1

# 默认年龄档，字段顺序同 `growth.Ages`。
DEFAULT_AGES: Ages = (24, 22, 20, 18)

# 默认阵型：3 DC、1 DL、1 DR、2 MC、1 AML、1 AMR、1 ST、1 GK，共 11 人。
DEFAULT_FORMATION: Formation = (
    ("gk", 1),
    ("sw", 0),
    ("dl", 1),
    ("dc", 3),
    ("dr", 1),
    ("dm", 0),
    ("ml", 0),
    ("mc", 2),
    ("mr", 0),
    ("aml", 1),
    ("amc", 0),
    ("amr", 1),
    ("st", 1),
    ("wbl", 0),
    ("wbr", 0),
)

# 位置键的顺序直接沿用默认阵型，页面表单和 `fm27.json` 都按它输出。
POSITIONS = tuple(position for position, _ in DEFAULT_FORMATION)

# 增长参数的取值范围。
ABILITY_MIN = 1
ABILITY_MAX = 200
AGE_MIN = 1
AGE_MAX = 100


def validate_formation(formation: Formation) -> None:
    """校验阵型位置、人数和总和。

    Args:
        formation: 位置和人数，位置用 `POSITIONS` 里的小写键。

    Raises:
        ValueError: 位置不认识、重复、人数为负数，或总人数不是 11。
    """
    seen: set[str] = set()
    total = 0
    for position, count in formation:
        if position not in POSITIONS:
            raise ValueError(f"unknown formation position {position!r}")
        if position in seen:
            raise ValueError(f"duplicate formation position {position!r}")
        seen.add(position)
        if count < 0:
            raise ValueError(f"formation count for {position} is negative")
        total += count
    if total != FORMATION_TOTAL:
        raise ValueError(
            f"formation must add up to {FORMATION_TOTAL}, got {total}"
        )


def validate_boost(delta: int, ages: Ages) -> None:
    """校验 `delta` 和四个年龄档。

    Args:
        delta: 每月增加的 CA。
        ages: 四个年龄档，顺序同 `DEFAULT_AGES`。

    Raises:
        ValueError: `delta` 不在 `1..=200`、年龄档不是四个值、任一档不在
            `1..=100`，或不满足 `seventy_age <= eighty_age <= ninety_age <= growth_age`。
    """
    if len(ages) != 4:
        raise ValueError(f"ages must have four values, got {len(ages)}")
    growth_age, ninety_age, eighty_age, seventy_age = ages
    if not ABILITY_MIN <= delta <= ABILITY_MAX:
        raise ValueError(f"{delta} is outside {ABILITY_MIN}..={ABILITY_MAX}")
    for value in (growth_age, ninety_age, eighty_age, seventy_age):
        if not AGE_MIN <= value <= AGE_MAX:
            raise ValueError(f"{value} is outside {AGE_MIN}..={AGE_MAX}")
    if not seventy_age <= eighty_age <= ninety_age <= growth_age:
        raise ValueError(
            "age limits must satisfy seventy <= eighty <= ninety <= growth, got "
            f"{seventy_age}/{eighty_age}/{ninety_age}/{growth_age}"
        )


def config_path() -> Path:
    """返回配置文件位置。

    Returns:
        打包后是 exe 同目录的 `fm27.json`，源码运行是 `python/fm27.json`。
    """
    if getattr(sys, "frozen", False):
        return Path(sys.executable).with_name("fm27.json")
    return Path(__file__).resolve().parents[1] / "fm27.json"


@dataclass(frozen=True)
class Config:
    """增长参数和阵型。

    Attributes:
        delta: 每月增加的 CA。
        ages: 四个年龄档。
        formation: 位置和人数，总和必须为 11。
    """

    delta: int
    ages: Ages
    formation: Formation = DEFAULT_FORMATION

    def __post_init__(self) -> None:
        """校验参数。

        Raises:
            ValueError: 参数不合法，规则见 `validate_boost` 和
                `validate_formation`。
        """
        validate_boost(self.delta, self.ages)
        validate_formation(self.formation)

    @classmethod
    def from_dict(cls, data: dict[str, object]) -> Config:
        """从 JSON 对象构造配置，并校验参数。

        Args:
            data: 含 `delta`、四个年龄键和可选的 `formation` 对象。

        Returns:
            合法的配置。`formation` 缺失时使用默认阵型。

        Raises:
            KeyError: 缺少增长字段。
            TypeError: 字段类型不对。
            ValueError: 参数超出范围、年龄顺序不对或阵型不合法。
        """
        if not isinstance(data, dict):
            raise TypeError("config must be an object")
        counts = {position: 0 for position in POSITIONS}
        raw_formation = data.get("formation")
        if raw_formation is not None:
            if not isinstance(raw_formation, dict):
                raise TypeError("formation must be an object")
            for position, count in raw_formation.items():
                key = str(position).lower()
                if key not in counts:
                    raise ValueError(f"unknown formation position {key!r}")
                counts[key] = int(count)
        formation = (
            DEFAULT_FORMATION
            if raw_formation is None
            else tuple(counts.items())
        )
        return cls(
            delta=int(data["delta"]),
            ages=(
                int(data["growth_age"]),
                int(data["ninety_age"]),
                int(data["eighty_age"]),
                int(data["seventy_age"]),
            ),
            formation=formation,
        )

    def to_dict(self) -> dict[str, object]:
        """返回可以直接写成 JSON 的字典。

        Returns:
            `delta`、四个年龄键和 `formation` 对象。
        """
        growth_age, ninety_age, eighty_age, seventy_age = self.ages
        return {
            "delta": self.delta,
            "growth_age": growth_age,
            "ninety_age": ninety_age,
            "eighty_age": eighty_age,
            "seventy_age": seventy_age,
            "formation": dict(self.formation),
        }

    @classmethod
    def load(cls, file: Path | None = None) -> Config:
        """读取配置；文件缺失或内容不合法时返回默认值。

        Args:
            file: 配置文件；省略时使用 `config_path()`。

        Returns:
            合法的配置。
        """
        file = file or config_path()
        try:
            return cls.from_dict(json.loads(file.read_text(encoding="utf-8")))
        except (OSError, KeyError, TypeError, ValueError):
            return cls(DEFAULT_DELTA, DEFAULT_AGES)

    def save(self, file: Path | None = None) -> None:
        """把配置写入 JSON 文件。

        Args:
            file: 配置文件；省略时使用 `config_path()`。
        """
        file = file or config_path()
        file.parent.mkdir(parents=True, exist_ok=True)
        data = self.to_dict()
        file.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
