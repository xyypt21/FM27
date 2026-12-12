"""增长参数的配置文件。

配置文件是一个 JSON 对象，包含 `delta` 和四个年龄档。打包后文件在 exe 旁边，
从源码运行时在 `python/fm27.json`。文件不存在或内容不合法时使用默认值，只有
网页端保存时才写入。
"""

from __future__ import annotations

import json
import sys
from dataclasses import dataclass
from pathlib import Path

from .growth import DEFAULT_AGES, DEFAULT_DELTA, AbilityAges, validate_boost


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
    """增长参数。

    Attributes:
        delta: 每月增加的 CA。
        ages: 四个年龄档。
    """

    delta: int
    ages: AbilityAges

    def __post_init__(self) -> None:
        """校验参数。

        Raises:
            ValueError: 参数不合法，规则见 `validate_boost`。
        """
        validate_boost(self.delta, self.ages)

    @classmethod
    def from_dict(cls, data: dict[str, object]) -> Config:
        """从 JSON 对象构造配置，并校验参数。

        Args:
            data: 含 `delta` 和四个年龄键的对象。

        Returns:
            合法的配置。

        Raises:
            KeyError: 缺少字段。
            TypeError: 字段不是整数。
            ValueError: 参数超出范围或年龄顺序不对。
        """
        return cls(
            delta=int(data["delta"]),
            ages=AbilityAges(
                growth_age=int(data["growth_age"]),
                ninety_age=int(data["ninety_age"]),
                eighty_age=int(data["eighty_age"]),
                seventy_age=int(data["seventy_age"]),
            ),
        )

    def to_dict(self) -> dict[str, int]:
        """返回可以直接写成 JSON 的字典。

        Returns:
            `delta` 和四个年龄键。
        """
        return {
            "delta": self.delta,
            "growth_age": self.ages.growth_age,
            "ninety_age": self.ages.ninety_age,
            "eighty_age": self.ages.eighty_age,
            "seventy_age": self.ages.seventy_age,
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
