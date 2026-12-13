"""桥返回的数据、增长计划和写入结果。

这里只有不可变数据类，不启动桥、不读游戏、不处理输出。
`client.py` 把 JSON 转成这些对象，`growth.py` 和 `controller.py` 再使用它们。
所有数据类都是 `@dataclass(frozen=True)`，创建后不能修改；需要新状态时新建对象。

数据方向：

```text
Rust ──status──► Status
Rust ──players─► Player ──growth.rate──► Player（带上限/EPA/ECA）
                                      └─growth.plan──► CaChange ──write_ca──► Rust
Rust ──write_ca 响应──► WriteResult
```

`Status`、`Player` 和 `WriteResult` 由 Rust 的输出构造；`growth.rate` 在读取后
把每名球员的上限、EPA 和 ECA 填回 `Player`，`growth.plan` 再基于这些字段生成
`CaChange`，作为 `write_ca` 的输入发回 Rust。`Status` 同时保存原始日期字符串和
解析出的年月，供网页显示和月份比较共用。
"""

from __future__ import annotations

from dataclasses import dataclass, field


@dataclass(frozen=True)
class Status:
    """桥的当前状态，同时用于网页显示和月份比较。

    由 Rust 的 `status` 输出构造，Python 不会把它发回 Rust。`game_date` 保留
    原始字符串给网页显示，构造时解析出 `year` 和 `month`；日期缺失或格式不对
    时年月都是 `None`。

    Attributes:
        game_date: `YYYY-MM-DD`；读不到日期时为 `None`。
        loads: 游戏启动以来读过的存档数；读不到时为 `None`。
        year: 从 `game_date` 解析出的四位年份；日期无效时为 `None`。
        month: 从 `game_date` 解析出的月份；日期无效时为 `None`。
    """

    game_date: str | None
    loads: int | None
    year: int | None = field(init=False, default=None)
    month: int | None = field(init=False, default=None)

    def __post_init__(self) -> None:
        """从 `game_date` 解析年月，格式不对时保持 `None`。"""
        year = month = None
        if self.game_date:
            try:
                year, month, _ = (int(part) for part in self.game_date.split("-"))
            except (TypeError, ValueError):
                year = month = None
        object.__setattr__(self, "year", year)
        object.__setattr__(self, "month", month)

    @classmethod
    def from_raw(cls, raw: dict) -> Status:
        """从桥返回的对象构造状态。

        Args:
            raw: `status` 命令的 `data`。

        Returns:
            新的 `Status`；缺失的日期和存档数保持 `None`。
        """
        return cls(
            game_date=raw.get("game_date"),
            loads=raw.get("loads"),
        )


@dataclass(frozen=True)
class Player:
    """Rust 读出的球员。

    由 Rust 输出构造；写 CA 时作为 `CaChange` 的一部分发回 Rust。

    Attributes:
        uid: 游戏里的球员 UID。
        name: 名和姓用空格连接。
        address: 球员对象地址；只在当前游戏进程内有效，写回时原样传给桥。
        kind: 人员区块偏移：`0` 是普通球员，`248`（`0xF8`）是球员兼教练，
            `None` 是灰人。
        age: 年龄，单位十分之一年。
        current_ability: 当前能力 CA。
        potential_ability: 潜在能力 PA。
        positions: 能踢的位置，按评分从高到低，例如 `("dc", "dm")`。
        loan: 租借方向：`"in"` 是租入，`"out"` 是租出，`None` 不是租借。
        ceiling: 最终上限，年龄档上限和 EPA 取小；由 `growth.rate` 在读取后
            填入，`0` 表示还没算。
        expected_pa: 预期 PA（EPA）；由 `growth.rate` 在读取后填入，`0` 表示
            还没算。
        expected_ca: 一年后的预期 CA（ECA）；由 `growth.rate` 在读取后填入，
            `0` 表示还没算。
    """

    uid: int
    name: str
    address: int
    kind: int | None
    age: int
    current_ability: int
    potential_ability: int
    positions: tuple[str, ...]
    loan: str | None = field(default=None, kw_only=True)
    ceiling: int = field(default=0, kw_only=True)
    expected_pa: int = field(default=0, kw_only=True)
    expected_ca: int = field(default=0, kw_only=True)

    @classmethod
    def from_raw(cls, raw: dict) -> Player:
        """从桥返回的对象构造球员。

        Args:
            raw: `players` 命令返回的单个球员对象。

        Returns:
            新的 `Player`。

        Raises:
            KeyError: JSON 里缺少任一必需字段。
        """
        return cls(
            uid=raw["uid"],
            name=raw["name"],
            address=raw["address"],
            kind=raw["kind"],
            age=raw["age"],
            current_ability=raw["current_ability"],
            potential_ability=raw["potential_ability"],
            positions=tuple(raw["positions"]),
            loan=raw.get("loan"),
        )

    @property
    def age_text(self) -> str:
        """返回一位小数的年龄，例如 `"24.5"`。

        只做整数除法和取模，不四舍五入，所以 `240` 显示为 `"24.0"`。
        """
        return f"{self.age // 10}.{self.age % 10}"


@dataclass(frozen=True)
class WriteResult:
    """`write_ca` 的整批结果。

    由 Rust 输出构造，Python 只读。

    整条命令成功时不抛异常，单条球员的失败放在 `failed` 里。

    Attributes:
        written: 写入成功的球员，键是 UID，值是写入后的 CA。
        failed: 写入失败的球员，键是 UID，值是 Rust 返回的失败原因。
    """

    written: dict[int, int]
    failed: dict[int, str]


@dataclass(frozen=True)
class CaChange(Player):
    """`growth.plan` 的输出，也是 `write_ca` 的输入。

    只在 Python 内由 `Player` 构造，不直接从 Rust 反序列化；只比 `Player` 多
    一个 `new_ca`。桥只接收 `Player` 的字段和 `new_ca`。

    Attributes:
        new_ca: 按 `delta` 和上限算出的新 CA。
    """

    new_ca: int
