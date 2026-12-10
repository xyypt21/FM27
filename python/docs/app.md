# 图形界面 `app.py`

`app.py` 只负责窗口布局、控件回调和界面生命周期。桥会话、预览、自动写入和月份监视都在 [controller.md](controller.md) 的 `Controller` 里；表格和对话框分别拆到 [ui.py](#ui-py) 与 [dialogs.py](#dialogs-py)。

## `App`

`App` 继承 `tk.Tk`，同时实现 `Controller` 的 `Listener` 接口：

- `on_status`：更新右上角状态文字；
- `on_counts`：更新左下角 `Players N | Will gain CA M`；
- `on_preview`：按年龄和姓名排序后填 `Preview` 表，`select=True` 时切到该页；
- `on_log`：追加带 `HH:MM:SS` 的日志。

界面标题是 `FM27 CA`，默认大小 `1020x680`，最小 `800x520`。

## 布局

顶部两个按钮：

- `Refresh status`：调用 `Controller.refresh`；
- `Growth settings`：打开 `GrowthSettingsDialog`。

右侧是连接状态文字，显示 `Connecting...`、`Disconnected` 或 `Connected | 日期 | loads N | read-only/read-write`。

中间是两个标签页：

- `Preview`：UID、姓名、年龄、旧 CA、CA 上限、新 CA、PA；
- `Log`：带时间戳的运行日志。

`Preview` 按年龄从小到大排序，年龄相同再按 `name.casefold()` 排序。`CA 上限` 直接取 `Change.ceiling`。左下角固定显示 `Players N | Will gain CA M`，除此之外不再显示其他文字。

## 启动

`__init__` 创建 `Controller(executable, self)`，安排 `after(0, self._startup)`。`_startup` 打开监视并立即执行第一次 `_watch_tick`，所以界面一启动就会自动连接、读取球员并生成预览。

## 刷新

`_on_refresh` 用 `_with_busy` 包住 `Controller.refresh`。`_with_busy` 会改鼠标指针，统一捕获 `BridgeError`、`OSError`、`ValueError`、`KeyError`、`TypeError`、`MonthError` 和 `RuntimeError`，交给 `_show_error` 显示。

## 月份监视

`_schedule_watch` 用 `after` 安排下一次 `_watch_tick`；`_watch_tick` 调用 `Controller.tick`，并在 `finally` 里安排下一轮。`_on_close` 会取消还没执行的 `after`。

`Controller.tick` 内部已经处理连接失败、`MonthError` 和普通异常，界面这一层不需要再区分错误类型。

## 设置

`settings` 和 `apply_settings` 只是转发给 `Controller`，供对话框读写当前 `delta` 和年龄档。设置只保存在内存里，重启界面会回到默认值 `delta=1`、年龄 `24/22/20/18`。

## 日志与错误

`_log` 在 `Log` 页追加带 `HH:MM:SS` 的行，并自动滚到底部。`_show_error` 把错误写进日志再弹 `messagebox`；遇到 `the club at 0x0 is not a club` 或 `the training manager was not found` 时会额外提示先读档并继续游戏。

## 关闭

`_on_close` 先停止监视、取消 `after`，再调用 `Controller.close` 关闭桥进程，最后 `destroy()` 窗口。

## 入口

```python
def main() -> None
```

`main` 用 `argparse` 接受一个可选参数 `--bridge`，不传时使用 `Bridge.default_bridge_path()` 的规则（程序同目录，否则仓库的 `target/debug/fm27-bridge.exe`），然后创建 `App` 并进入 `mainloop()`。

## `ui.py`

通用 ttk 工具，不含业务状态：

- `make_table(parent, columns)`：创建带滚动条的只读表格；
- `fill_table(tree, rows)`：清空表格再写入新行；
- `center_window(window, parent)`：把对话框放到父窗口中央；
- `status_text(status)`：把 `Status` 转成状态栏文字，未连接时返回 `Disconnected`。

## `dialogs.py`

`GrowthSettingsDialog` 编辑五个整数：

- `Delta`，范围 `1..=200`；
- `Growth age`、`90% age`、`80% age`、`70% age`，范围都是 `1..=100`。

按 `OK` 时先读成整数，再用 `boost.validate_boost` 校验范围和顺序；失败时把错误显示在红字里，不关闭窗口。校验通过后调用父窗口的 `apply_settings` 并关闭对话框。`Enter` 等同 `OK`，`Escape` 取消，对话框用 `grab_set()` 变成模态。

## 已知边界

`status` 反映的是桥里有没有会话，不是游戏进程是否存活。游戏在连接后退出时，桥可能仍返回 `connected=True` 而日期为 `None`，界面会停在 `waiting for the in-game date`，直到桥进程出错或用户重新启动界面。
