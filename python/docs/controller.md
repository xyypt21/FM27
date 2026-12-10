# 状态机 `controller.py`

`controller.py` 负责桥会话、预览计划、自动写入和月份监视，不依赖 Tkinter。界面通过一组回调接收状态、人数、预览和日志，所以这部分逻辑可以单独测试，也便于换界面。

## `Listener`

```python
class Listener(Protocol):
    def on_status(self, status: Status | None) -> None: ...
    def on_counts(self, players: int, changes: int) -> None: ...
    def on_preview(self, changes: Sequence[Change], select: bool) -> None: ...
    def on_log(self, message: str) -> None: ...
```

`Controller` 只调用这四个方法，不直接操作控件。`select` 为真时界面应切到预览页。

## `POLL_INTERVAL_MS`

轮询间隔写死 10 秒，和原来的 `fm27-month-ca` 保持一致。`Controller` 不自己调度定时器，由界面用 `after` 每 10 秒调用一次 `tick`。

## `same_state`

```python
def same_state(left: Status | None, right: Status | None) -> bool
```

比较两次状态是否还是同一个月、同一个存档：把两者都转成 `Observation` 后比较，写权限和界面刷新不影响结果。任意一边为空、未连接或没有日期时返回 `False`，写入前用它确认预览没有过期。

## `Controller`

`Controller(executable, listener)` 保存当前桥、基线观察、待写计划、增长参数和两个人数。主要方法：

### `settings` / `apply_settings`

读取或更新 `delta` 和 `AbilityAges`。更新后写一条日志，默认值是 `delta=1`、年龄 `24/22/20/18`。

### `refresh`

```python
def refresh(self) -> tuple[Player, ...]
```

依次执行：

1. `_ensure_bridge` 确保已连接；
2. 读 `status`，通过 `on_status` 更新状态栏；
3. 读 `players`，通过 `on_counts` 更新球员总人数；
4. 用当前参数生成预览，通过 `on_preview(changes, select=True)` 填表并切页。

`_ensure_bridge` 只在没有桥时启动进程，默认以 `writable=False` 连接；连接失败会先关闭刚启动的桥再抛出异常。

### `write_pending`

```python
def write_pending(self) -> WriteResult
```

写入当前预览，只在月份前进后由 `tick` 调用：

1. 没有待写计划或没有预览时抛 `preview first; there is nothing to write`；
2. 重新读 `status`，用 `same_state` 和预览时的状态比较，不一致就丢弃计划并要求重新预览；
3. 如果会话还是只读，重新 `connect(writable=True)`，再比较一次状态；
4. 调 `bridge.write_ca(changes)`；
5. 有 `failed` 时清空待写计划，把前三条原因拼进错误信息抛出；
6. 全部成功时清空待写计划和预览表，日志记录写入人数，再安静地重读球员。

同一批里成功的条目不会回滚，失败的条目也不会自动重试，避免同一月份重复加 CA。

### `tick`

```python
def tick(self) -> None
```

执行一轮月份检查，错误写进日志，不抛给界面：

1. `_ensure_bridge` 确保连接；
2. 读 `status`；如果 `status` 调用本身失败，关闭桥并交给下面的异常处理；
3. 通过 `on_status` 更新状态栏，再转成 `Observation`；没有日期时只在第一次记一条 `waiting for the in-game date` 日志，然后结束这一轮；
4. 如果还没读过球员，读取球员、生成第一次预览并记录人数；
5. 没有基线时只记录基线，不写入；
6. 有基线时调用 `monitor.compare`，然后把基线更新为当前观察。

`compare` 的三种结果：

- `LOADED`：清空待写计划和预览，重新读球员，日志记录新基线；
- `ADVANCED`：重新生成计划；有计划就调用 `write_pending`，没有就记录 `no CA changes`；
- `UNCHANGED`：什么也不做。

`MonthError` 会重置基线、清空待写计划和预览，并把原因写进日志。其他异常只在错误文字变化时记一次日志，避免游戏未运行时每 10 秒刷屏。

### `close`

关闭桥进程并丢弃引用，可重复调用。界面关闭窗口时调用它。

## 人数与日志

`_count_players` 只更新球员总人数，不维护球员表；`_set_preview` 更新预计增长人数并调用 `on_preview`，两者变化后都通过 `on_counts(players, changes)` 通知界面。所有运行日志都走 `on_log`，`Controller` 不知道日志控件是什么。
