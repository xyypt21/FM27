# 增长规则

增长规则实现在 `python/fm27/boost.py`。桥只提供 `players` 和 `write_ca`，不计算年龄档，也不决定哪些球员要加 CA。

## `AbilityAges`

```python
@dataclass(frozen=True)
class AbilityAges:
    growth_age: int
    ninety_age: int
    eighty_age: int
    seventy_age: int
```

CA 上限只按年龄分档，百分比固定：

| 年龄 | CA 上限 |
| --- | --- |
| 17.0 岁及以下 | PA 的 70% |
| 19.0 岁及以下 | PA 的 80% |
| 21.0 岁及以下 | PA 的 90% |
| 23.0 岁及以下 | PA |
| 超过 23.0 岁 | 不修改 |

`age` 由 Rust 在读取球员时按出生日期和游戏日期算好，单位是十分之一年，截断到一位小数。Python 直接和四个整岁上限比较，例如 21.4 岁已经超过 21.0，不再按 90% 处理，而是进入 23 岁档；23.1 岁直接跳过。

默认年龄档是 `24 / 22 / 20 / 18`，可以在界面里修改。每个年龄必须在 `1..=100` 内，并且满足 `seventy_age <= eighty_age <= ninety_age <= growth_age`。

## `validate_boost`

```python
def validate_boost(delta: int, ages: AbilityAges) -> AbilityAges
```

增 CA 的输入集中在这里校验：

- `delta` 必须在 `1..=200`；
- 四个年龄都在 `1..=100`；
- `seventy_age <= eighty_age <= ninety_age <= growth_age`。

不合法时抛出 `BoostError`。`plan` 会先调用它，参数错误在读取名单之后、写入之前就会失败。

## `plan`

```python
def plan(
    players: Iterable[Player],
    delta: int,
    ages: AbilityAges,
) -> tuple[Change, ...]
```

只算不写：

1. 用 `validate_boost` 校验 `delta` 和年龄档；
2. 遍历 Rust 返回的 `Player`；
3. 超过 `growth_age` 的直接跳过；
4. 按年龄取 PA 的固定比例作为 CA 上限；
5. 把 CA 增加 `delta`，不超过上限；
6. 只返回 `new_ca > current_ability` 的条目。

`Change` 包含 UID、姓名、地址、当前 CA、预计新 CA 和 PA。地址只在当前游戏进程内有效，写回时原样传给桥。

## 写入

Python 不直接写内存。`plan` 的结果交给 `Bridge.write_ca`，由桥调用 Rust 的 `write_player_ability`：

1. 确认会话有写权限；
2. 确认对象仍是球员；
3. 确认地址上的 UID 没变；
4. 确认地址上的旧 CA 没变；
5. 拒绝高于 PA 的新 CA；
6. 写入后回读确认。

因此即使 Python 的年龄档算错，Rust 也不会把 CA 写到 PA 以上。单条失败只出现在 `write_ca` 的 `failed` 里，不影响其他条目。

## 月份监视

`python/fm27/monitor.py` 只负责比较日期：

- 第一次读到日期时记基线，不写；
- 存档计数变化时重置基线，不写；
- 月份没变时什么也不做；
- 月份前进一个月时返回 `ADVANCED`，由界面调用 `plan`；
- 日期倒退或一次跨过多个月时抛出 `MonthError`。

轮询间隔由界面写死为 10 秒。先后顺序和原来的 `fm27-month-ca` 一致：读档检测优先于月份比较。

## 测试

```text
python -m unittest discover -s python/tests -t python
```

`test_boost.py` 覆盖年龄档边界、`delta`/年龄范围、顺序校验和计划结果；`test_monitor.py` 覆盖月份差、读档和错误日期。
