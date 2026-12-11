"""桥返回的数据、增长计划和写入结果。

这里只有不可变数据类，不启动桥、不读游戏、不处理输出。
`bridge.py` 把 JSON 转成这些对象，`boost.py` 和 `cli.py` 再使用它们。
所有数据类都是 `@dataclass(frozen=True)`，创建后不能修改；需要新状态时新建对象。

数据方向：

```text
Rust ──status──► Status ──► Observation
Rust ──players─► Player ──boost.plan──► CaChange ──write_ca──► Rust
Rust ──write_ca 响应──► WriteResult
```

`Status`、`Player` 和 `WriteResult` 由 Rust 的输出构造；`CaChange` 在 Python 内
由 `Player` 生成，再作为 `write_ca` 的输入发回 Rust；`Observation` 只用于 Python
的月份比较，不会发给 Rust。
"""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Status:
    """桥的当前状态，对应 `status` 命令的返回值。

    由 Rust 输出构造，Python 不会把它发回 Rust。

    Attributes:
        game_date: `YYYY-MM-DD`；读不到日期时为 `None`。
        loads: 游戏启动以来读过的存档数；读不到时为 `None`。
    """

    game_date: str | None
    loads: int | None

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
    """

    uid: int
    name: str
    address: int
    kind: int | None
    age: int
    current_ability: int
    potential_ability: int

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
        )

    @property
    def age_text(self) -> str:
        """返回一位小数的年龄，例如 `"24.5"`。

        只做整数除法和取模，不四舍五入，所以 `240` 显示为 `"24.0"`。
        """
        return f"{self.age // 10}.{self.age % 10}"


@dataclass(frozen=True)
class Observation:
    """一次月份观察，只保留年和月。

    由 `Status` 派生，只用于 Python 的月份比较，不会发给 Rust。

    用于月份监视的基线比较，不保存完整的游戏日期。

    Attributes:
        year: 四位年份。
        month: 月份。
        loads: 存档计数；读不到时为 `None`。
    """

    year: int
    month: int
    loads: int | None

    @classmethod
    def from_status(cls, status: Status) -> Observation | None:
        """从桥状态构造观察。

        Args:
            status: `status` 命令的结果。

        Returns:
            新的观察；`game_date` 为空或不是 `年-月-日` 三段整数时返回 `None`。
        """
        if not status.game_date:
            return None
        try:
            year, month, _ = (int(part) for part in status.game_date.split("-"))
        except (TypeError, ValueError):
            return None
        return cls(year=year, month=month, loads=status.loads)

    def label(self) -> str:
        """返回 `YYYY-MM` 形式的标签。"""
        return f"{self.year:04}-{self.month:02}"

    def months_since(self, previous: Observation) -> int:
        """计算距离 `previous` 的月份差。

        Args:
            previous: 上一次观察。

        Returns:
            月份差；负数表示日期倒退。
        """
        return (self.year - previous.year) * 12 + self.month - previous.month

    def load_changed(self, previous: Observation) -> bool:
        """判断两次观察之间是否读过存档。

        Args:
            previous: 上一次观察。

        Returns:
            两次 `loads` 都有值且不相等时返回 `True`；任一次读不到存档数时
            无法判断，返回 `False`。
        """
        return (
            previous.loads is not None
            and self.loads is not None
            and previous.loads != self.loads
        )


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
    """`boost.plan` 的输出，也是 `write_ca` 的输入。

    只在 Python 内由 `Player` 构造，不直接从 Rust 反序列化。

    名字对应 Rust 的 `CaChange`，但这里用扁平继承 `Player`，并多一个只用于显示的
    `ceiling`；桥只接收 `player` 的字段和 `new_ca`。

    Attributes:
        new_ca: 按 `delta` 和上限算出的新 CA。
        ceiling: 这个年龄档允许的最高 CA，由 `plan` 算好后带进表格。
    """

    new_ca: int
    ceiling: int
