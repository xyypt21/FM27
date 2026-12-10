# 图形界面 `app.py`

`app.py` 是唯一使用 Tkinter 的模块。它把桥、增长规则和月份监视串起来：启动后自动连接游戏，读取球员并预览，之后每 10 秒检查日期，月份前进时自动写入 CA。

## 常量与工具

```python
POLL_INTERVAL_MS = 10_000
```

轮询间隔写死 10 秒，和原来的 `fm27-month-ca` 保持一致。

```python
def same_state(left: Status | None, right: Status | None) -> bool
```

比较两次状态是否还是同一个月、同一个存档：把两者都转成 `Observation` 后比较，写权限和界面刷新不影响结果。任意一边为空、未连接或没有日期时返回 `False`，写入前用它确认预览没有过期。

## `GrowthSettingsDialog`

增长设置对话框，编辑五个整数：

- `Delta`，范围 `1..=200`；
- `Growth age`、`90% age`、`80% age`、`70% age`，范围都是 `1..=100`。

按 `OK` 时先读成整数，再用 `boost.validate_boost` 校验范围和顺序；失败时把错误显示在红字里，不关闭窗口。校验通过后调用父窗口的 `apply_settings` 并关闭对话框。`Enter` 等同 `OK`，`Escape` 取消，对话框用 `grab_set()` 变成模态。

设置只保存在主窗口内存里，重启界面会回到默认值 `delta=1`、年龄 `24/22/20/18`。

## `App` 的状态

主窗口在 `__init__` 里初始化这些关键字段：

- `_bridge`：当前 `Bridge`，没有连接时为 `None`；
- `_watching`、`_watch_job`：监视是否开启、下一次 `after` 的句柄；
- `_baseline`：上一次月份观察，第一次读到日期后才设置；
- `_pending_changes`、`_pending_status`：当前预览的计划和生成计划时的游戏状态；
- `_players_loaded`：是否已经读过球员；
- `_last_watch_error`：上一次监视错误，用来避免每 10 秒重复写日志；
- `_player_count`、`_preview_count`：左下角的两个人数；
- `_delta`、`_ages`：当前增长参数。

界面标题是 `FM27 CA`，默认大小 `1020x680`，最小 `800x520`。

## 布局

顶部两个按钮：

- `Refresh status`：手动刷新；
- `Growth settings`：打开设置对话框。

右侧是连接状态文字，显示 `Connecting...`、`Disconnected` 或 `Connected | 日期 | loads N | read-only/read-write`。

中间是两个标签页：

- `Preview`：UID、姓名、年龄、旧 CA、CA 上限、新 CA、PA；
- `Log`：带时间戳的运行日志。

`Preview` 按年龄从小到大排序，年龄相同再按 `name.casefold()` 排序。`CA 上限` 是当前年龄档允许的最高 CA，等于 `boost.AbilityAges.ceiling` 的结果。左下角固定显示 `Players N | Will gain CA M`，不再显示其他文字。

## 启动与连接

`__init__` 最后安排 `after(0, self._startup)`。`_startup` 打开监视并立即执行第一次 `_watch_tick`。

`_ensure_bridge` 的行为：

1. 已有桥就直接返回；
2. 没有桥就 `Bridge.start`，再以 `writable=False` 调 `connect`；
3. 连接失败时关闭刚启动的桥并把异常抛给调用方；
4. 连接成功才保存到 `_bridge`，并把 `_players_loaded` 置为假。

所以正常运行时桥一直复用，只有启动、断线或主动关闭后才重新创建。连接默认只读，只有写入前才升级为读写。

## 刷新与读取

`_on_refresh` 用 `_with_busy` 包住 `_refresh`。`_with_busy` 会改鼠标指针，统一捕获 `BridgeError`、`OSError`、`ValueError`、`KeyError`、`TypeError`、`MonthError` 和 `RuntimeError`，交给 `_show_error` 显示。

`_refresh` 依次做四件事：

1. `_ensure_bridge` 确保已连接；
2. 读 `status`，更新状态栏；
3. 读 `players`，更新球员总人数；
4. 用当前参数重新生成预览，并切到 `Preview` 页。

`_load_players` 只在读取成功后把 `_players_loaded` 置为真；`_count_players` 只更新球员总人数，不再维护球员表。`_load_players_quietly` 在写入成功后重新读球员，失败只写日志，不弹错误框。

## 预览

`_plan(status, players=None)` 是预览入口：

1. 没有传入球员时自己调用 `players`；
2. 用 `boost.plan` 生成 `Change` 元组；
3. 填 `Preview` 表并更新预计增长人数；
4. 记住 `_pending_changes` 和 `_pending_status`；
5. 自动切到 `Preview` 页。

`_fill_preview` 传空元组时清空表并把预计增长人数置零。表里的 `CA 上限` 直接取 `Change.ceiling`，和 `boost.plan` 用的是同一个 `AbilityAges.ceiling` 结果。

## 自动写入

写入只由月份前进触发，没有单独按钮。`_write_pending` 的顺序：

1. 没有待写计划或没有预览时抛 `preview first; there is nothing to write`；
2. 重新读 `status`，用 `same_state` 和预览时的状态比较，不一致就丢弃计划并要求重新预览；
3. 如果会话还是只读，重新 `connect(writable=True)`，再比较一次状态；
4. 调 `bridge.write_ca(changes)`；
5. 有 `failed` 时清空待写计划，把前三条原因拼进错误信息抛出；
6. 全部成功时清空待写计划和预览表，日志记录写入人数，再安静地重读球员。

同一批里成功的条目不会回滚，失败的条目也不会自动重试，避免同一月份重复加 CA。

## 月份监视

`_schedule_watch` 用 `after` 安排下一次 `_watch_tick`；`_on_close` 会取消还没执行的 `after`。

每轮 `_watch_tick`：

1. `_ensure_bridge` 确保连接；
2. 读 `status`；如果 `status` 调用本身失败，关闭桥并把异常交给统一错误处理；
3. 更新状态栏，转成 `Observation`；没有日期时只在第一次记一条 `waiting for the in-game date` 日志，然后结束这一轮；
4. 如果还没读过球员，读取球员、生成第一次预览并记录人数；
5. 没有基线时只记录基线，不写入；
6. 有基线时调用 `monitor.compare`，然后把基线更新为当前观察。

`compare` 的三种结果：

- `LOADED`：清空待写计划和预览，重新读球员，日志记录新基线；
- `ADVANCED`：重新生成计划；有计划就自动调用 `_write_pending`，没有就记录 `no CA changes`；
- `UNCHANGED`：什么也不做。

`MonthError` 会重置基线、清空待写计划和预览，并把原因写进日志。其他异常只在错误文字变化时记一次日志，避免游戏未运行时每 10 秒刷屏。无论成功还是失败，`finally` 都会安排下一轮。

## 状态栏、计数与日志

`_show_status` 在 `None` 或 `connected=False` 时显示 `Disconnected`；连接时显示日期、存档数（未知时写 `unknown`）和 `read-only`/`read-write`。

`_update_counts` 更新左下角的 `Players N | Will gain CA M`，除此之外不再显示其他文字。`_log` 在 `Log` 页追加带 `HH:MM:SS` 的行，并自动滚到底部。`_show_error` 把错误写进日志再弹 `messagebox`；遇到 `the club at 0x0 is not a club` 或 `the training manager was not found` 时会额外提示先读档并继续游戏。

## 关闭

`_on_close` 先停止监视、取消 `after`，再 `_close_bridge` 发 `quit` 关闭桥进程，最后 `destroy()` 窗口。`_close_bridge` 可以处理还没有桥的情况，并把 `_players_loaded` 重置为假。

## 入口

```python
def main() -> None
```

`main` 用 `argparse` 接受一个可选参数 `--bridge`，不传时使用 `Bridge.default_bridge_path()` 的规则（`FM27_BRIDGE` 或 `target/debug/fm27-bridge.exe`），然后创建 `App` 并进入 `mainloop()`。

## 已知边界

`status` 反映的是桥里有没有会话，不是游戏进程是否存活。游戏在连接后退出时，桥可能仍返回 `connected=True` 而日期为 `None`，界面会停在 `waiting for the in-game date`，直到桥进程出错或用户重新启动界面。
