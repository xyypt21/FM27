# 数据模型 `model.py`

`model.py` 只放不可变数据类和一个年龄格式化函数，不启动桥、不读游戏、不依赖 Tkinter。`bridge.py` 把 JSON 转成这些对象，`boost.py` 和 `app.py` 再使用它们。

所有数据类都是 `@dataclass(frozen=True)`，创建后不能修改；需要新状态时新建对象。

## `format_age`

```python
def format_age(tenths: int) -> str
```

把 Rust 返回的“十分之一年”格式化成一位小数：`245` 变成 `"24.5"`，`240` 变成 `"24.0"`。

只做整数除法和取模，没有四舍五入；Rust 已经在读取时截断到一位小数。

## `Status`

桥的当前状态，对应 `status` 和 `connect` 的返回值：

```python
@dataclass(frozen=True)
class Status:
    connected: bool
    game_date: str | None
    loads: int | None
    writable: bool
```

- `connected`：桥里有没有会话；
- `game_date`：`YYYY-MM-DD`，读不到时为 `None`；
- `loads`：游戏启动以来读过的存档数，读不到时为 `None`；
- `writable`：当前会话能不能写。

`Status.from_raw` 用 `raw.get` 读取字段，缺失的日期和存档数会保持 `None`；`connected` 和 `writable` 会转成 `bool`。

## `Player`

Rust 读出的球员：

```python
@dataclass(frozen=True)
class Player:
    uid: int
    name: str
    address: int
    kind: int | None
    age: int
    current_ability: int
    potential_ability: int
```

- `address` 只在当前游戏进程里有效，写回时原样传给桥；
- `kind` 是人员区块偏移：`0` 是普通球员，`248`（`0xF8`）是球员兼教练，`None` 是灰人；
- `age` 是十分之一年；
- `from_raw` 要求 JSON 里这些字段都存在，缺字段会抛 `KeyError`。

`age_text` 返回一位小数的年龄。`kind_text` 返回界面文字：`None` 是 `Unknown`，`0xF8` 是 `Player/coach`，其他值都是 `Player`。

## `Observation`

用于月份监视的一次观察，只保留年和月：

```python
@dataclass(frozen=True)
class Observation:
    year: int
    month: int
    loads: int | None
```

`Observation.from_status` 在这些情况下返回 `None`：

- `status.connected` 为假；
- `status.game_date` 为空；
- 日期不是 `年-月-日` 三段整数。

所以界面拿到 `None` 时会显示 `waiting for the in-game date`，而不是拿坏日期去比较。

`label` 返回 `YYYY-MM`。`months_since(previous)` 用年和月算月份差，负数表示日期倒退。`load_changed(previous)` 只在两次 `loads` 都有值且不相等时返回真；任意一次读不到存档数就无法判断，返回假。

## `Change`

`boost.plan` 的输出，也是 `write_ca` 的输入：

```python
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
```

它比 `Player` 多一个 `new_ca` 和 `ceiling`。`ceiling` 是这个年龄档允许的最高 CA，由 `plan` 算好后直接带进界面，预览表不再重复计算。`address`、`kind`、`age` 和 PA 都从原球员复制，写入时一起发回桥。`from_raw` 和 `age_text` 与 `Player` 的行为一致。

## 写入结果

```python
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
```

`write_ca` 整条命令始终成功，单条球员的失败放在 `failed` 里；`written` 和 `failed` 都是元组。界面按 `failed` 决定是否报错，按 `written` 记录写了几人。
