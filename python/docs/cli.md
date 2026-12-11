# 命令行 `cli.py`

`cli.py` 提供不需要 Tkinter 的命令行入口，负责参数解析、读取桥数据、打印表格和运行月份监视。增长规则仍在 `boost.py`，月份状态机仍在 `controller.py`，命令行不复制业务逻辑。

## 命令

```text
python -m fm27 status
python -m fm27 players
python -m fm27 preview [增长参数]
python -m fm27 watch [增长参数]
python -m fm27 ui
```

不带子命令时等价于 `ui`，保持原来的图形界面启动方式。

`status` 和 `players` 只读一次。`preview` 读取球员并调用 `boost.plan`，只打印计划，不写入。`watch` 使用 `Controller` 每 10 秒调用一次 `tick`，月份前进时自动写入。

## 增长参数

`preview` 和 `watch` 支持：

```text
--delta N
--growth-age N
--ninety-age N
--eighty-age N
--seventy-age N
```

默认值和 `boost.py` 里的 `DEFAULT_DELTA`、`DEFAULT_AGES` 相同。解析后统一调用 `boost.validate_boost`，所以范围、顺序和整数除法规则与图形界面完全一致。

## 输出

`status` 打印游戏日期和存档计数。`players` 打印 UID、姓名、年龄、CA 和 PA。`preview` 打印 UID、姓名、年龄、CA、CA 上限、预计新 CA 和 PA，最后给出球员总数和预计增长人数。

表格使用固定宽度对齐；中文按两列计算。`watch` 的日志带 `HH:MM:SS` 时间前缀，每次生成的计划会先打印出来，再写入。

## 错误

桥进程启动失败、游戏未运行、响应错误或增长参数不合法时，错误写到标准错误，命令返回 `1`。`watch` 中的轮询错误由 `Controller` 记录并继续重试；按 `Ctrl+C` 停止并正常关闭桥。

## 测试

`python/tests/test_cli.py` 使用假的桥检查参数映射、默认值、错误返回、`status`、`players`、`preview` 输出和监听器格式，不连接游戏。
