# 月份监视 `monitor.py`

`monitor.py` 只做一件事：比较前后两次 `Observation`，判断游戏日期是没变、前进一个月、倒退，还是读档了。它不读游戏、不写 CA，也不负责 10 秒定时。

## `MonthError`

日期倒退或一次跨过多个月时抛出，继承 `RuntimeError`。`Controller` 捕获后重置基线，等待下一次观察。

## `MonthAction`

```python
class MonthAction(Enum):
    UNCHANGED = "unchanged"
    LOADED = "loaded"
    ADVANCED = "advanced"
```

- `UNCHANGED`：月份没变，什么也不做；
- `LOADED`：存档计数变化，说明读了存档或重启了游戏；
- `ADVANCED`：月份正好前进一个月，可以计算并写入增长。

## `compare`

```python
def compare(previous: Observation, current: Observation) -> MonthAction
```

判断顺序是固定的：

1. 先看 `current.load_changed(previous)`，有变化就是 `LOADED`；
2. 再算 `current.months_since(previous)`；
3. 月份差为 0 返回 `UNCHANGED`；
4. 月份差为 1 返回 `ADVANCED`；
5. 月份差大于 1 抛 `MonthError`，提示月份跳得太快；
6. 月份差小于 0 抛 `MonthError`，提示日期倒退。

读档优先于月份比较，所以读档后即使日期也变了，也不会误判成一次增长。

## 与 `Observation` 的关系

`Observation.load_changed` 只在两次 `loads` 都有值且不相等时返回真。任意一次读不到存档数，就无法判断读档，`compare` 会继续比较月份。

`Observation.from_status` 在未连接、没有日期或日期格式不对时返回 `None`。调用方拿到 `None` 时不调用 `compare`，只记录等待日期。

## 结果示例

| 上一次 | 这一次 | 结果 |
| --- | --- | --- |
| `2026-07`，loads 3 | `2026-07`，loads 3 | `UNCHANGED` |
| `2026-07`，loads 3 | `2026-08`，loads 3 | `ADVANCED` |
| `2026-07`，loads 3 | `2026-07`，loads 4 | `LOADED` |
| `2026-07`，loads 3 | `2026-09`，loads 3 | `MonthError` |
| `2026-07`，loads 3 | `2026-06`，loads 3 | `MonthError` |

## 定时由 `cli.py watch` 负责

实际轮询在 `cli.py` 里，间隔写死 `POLL_INTERVAL_MS = 10_000`。第一次读到日期时只记基线，不调用 `compare`；之后每一轮把旧基线作为 `previous`、新观察作为 `current`。
