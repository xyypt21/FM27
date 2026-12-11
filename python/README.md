# FM27 Python 命令行与界面

Python 端负责增长规则、月份监视和写入调度。Rust 只负责读取名单和写回 CA。

```text
Python CLI / GUI
  ├─ boost.py        年龄档、PA 比例、计划
  ├─ monitor.py      月份和读档判断
  │  subprocess + 一行 JSON
  ▼
rust/target/debug/fm27-bridge.exe
  │
  ▼
fm27-read
```

## 先构建桥

在 `rust/` 目录：

```text
cargo build -p fm27-bridge
```

成功后优先使用程序同目录的 `fm27-bridge.exe`，没有时使用仓库的 `rust/target/debug/fm27-bridge.exe`。

## 命令行

在 `python/` 目录下运行：

```text
python -m fm27 status
python -m fm27 players
python -m fm27 preview
python -m fm27 watch
```

不带子命令或使用 `ui` 时打开 Tkinter 窗口：

```text
python -m fm27
python -m fm27 ui
```

各命令的作用：

- `status`：只读一次游戏日期和存档计数，打印后退出；
- `players`：读取主控球队球员，按年龄排序打印 UID、姓名、年龄、CA 和 PA；
- `preview`：读取球员并打印下一个月会加 CA 的名单，不写入；
- `watch`：每 10 秒检查一次日期，月份前进时自动写入，按 `Ctrl+C` 停止。

`preview` 和 `watch` 接受同一组增长参数：

```text
--delta N
--growth-age N
--ninety-age N
--eighty-age N
--seventy-age N
```

例如：

```text
python -m fm27 preview --delta 2
python -m fm27 watch --growth-age 23 --ninety-age 21
```

参数校验和图形界面完全一致，详细说明见 [docs/cli.md](docs/cli.md) 和 [docs/boost.md](docs/boost.md)。

## 图形界面

```text
python python/fm27_preview.pyw
```

也可以在 `python/` 目录下：

```text
python -m fm27 ui
```

需要 Python 3.10 以上；界面使用标准库 `tkinter`，不需要安装第三方包。

界面功能：

- 启动后自动连接游戏，读取状态和名单，自动做一次预览，并开始月份监视；连接失败时每 10 秒自动重试；
- `Growth settings`：打开对话框修改 `Delta` 和四个年龄档，按 `OK` 时校验；
- 月份前进时自动写入，不需要确认，也没有单独的写入按钮；
- `Log` 页：记录连接、读档、月份推进、写入结果和错误。

月份监视始终开启，每 10 秒检查一次日期。`Preview` 页显示 UID、姓名、年龄、CA、CA 上限、预计新 CA 和 PA，按年龄从小到大排列。左下角只显示球员总人数和预计增加 CA 的人数。

## 增长规则

规则在 `python/fm27/boost.py`，详细说明见 [docs/boost.md](docs/boost.md)。

默认参数：

```text
Delta       1
Growth age  24
90% age     22
80% age     20
70% age     18
```

年龄显示为一位小数，例如 `24.5`；桥返回的原始值是十分之一年。`delta` 必须在 `1..=200`，四个年龄必须在 `1..=100`，并满足 `seventy <= eighty <= ninety <= growth`。

## 月份监视

轮询间隔写死 10 秒。

- 第一次读到日期时只记基线，不写；
- 存档计数变化时判定为读档，只重置基线并重新读取球员，不写；
- 月份没变时什么也不做；
- 月份前进正好一个月时重新计算计划并自动写入；
- 日期倒退或一次跳过一个月时记录错误、重置基线并继续监视；
- 写入失败会记录错误并继续监视；

写前会再读一次日期和存档计数；和预览时不一致就丢弃计划，要求重新预览。写入失败的球员不会重试，避免同一月份重复加 CA。

## 写入安全

- 桥启动时自动以只读方式连接，只在写入 CA 时由桥内部切换成读写会话；
- 写入前比较日期和存档计数；
- Rust 在写入时重新读取 PA，拒绝高于 PA 的新 CA；
- 写入后回读确认；
- 单条失败会显示在日志和错误框里，不会静默跳过。

## 代码结构

```text
python/
  fm27/
    bridge.py      启动桥、发送 JSON、解析响应
    model.py       Status、Player、Change、Observation、WriteResult
    boost.py       年龄档、校验和计划
    monitor.py     月份和读档比较
    controller.py  桥会话、预览、自动写入和月份监视
    cli.py         命令行 status、players、preview、watch 和表格输出
    ui.py          表格、居中和状态栏文字
    dialogs.py     增长设置对话框
    app.py         tkinter 窗口和布局
    __main__.py    python -m fm27 入口
  docs/           各模块说明，入口是 docs/README.md
  fm27_preview.pyw 直接脚本入口
  tests/           不需要游戏的单元测试
```

`bridge.py` 不包含 FM 读取逻辑；它只是 `rust/crates/fm27-bridge/src/bridge.rs` 的客户端。`cli.py` 和 `app.py` 共用 `controller.py` 的月份状态机，增长规则只在 `boost.py` 里实现一份。

## 测试

在仓库根目录：

```text
python -m unittest discover -s python/tests -t python
```

这些测试只验证增长规则、月份比较、协议封装、字段转换、命令行输出和控制器状态机，不连接游戏。真正的读取和写入仍需要 FM27 正在运行。

## 常见错误

- `bridge not found`：先运行 `cargo build -p fm27-bridge`；
- `the club at 0x0 is not a club`：游戏通常还停在主菜单或没有继续存档，读档并继续后界面会自动重连；
- `the bridge is not running`：等待自动重试。
