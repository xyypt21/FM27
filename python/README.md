# FM27 Python 界面

Python 界面负责增长规则、月份监视和确认写入。Rust 只负责读取名单和写回 CA。

```text
Python GUI
  ├─ boost.py        年龄档、PA 比例、计划
  ├─ monitor.py      月份和读档判断
  │  subprocess + 一行 JSON
  ▼
target/debug/fm27-bridge.exe
  │
  ▼
fm27-read
```

## 先构建桥

在仓库根目录：

```text
cargo build -p fm27-read --bin fm27-bridge
```

成功后使用 `target/debug/fm27-bridge.exe`。如果桥放在别处，设置环境变量 `FM27_BRIDGE` 或启动时传 `--bridge <路径>`。

## 启动

```text
python python/fm27_preview.py
```

也可以在 `python/` 目录下：

```text
python -m fm27
```

需要 Python 3.10 以上；界面使用标准库 `tkinter`，不需要安装第三方包。

## 界面功能

- `Connect`：以只读方式连接游戏，读取状态、名单，并做一次预览；
- `Disconnect`：停止监视、关闭桥进程、清空表格；
- `Refresh status`：只刷新日期、存档计数和写权限；
- `Load players`：重新读取人类经理控制的所有球队球员；
- `Preview CA`：按 `Delta` 和四个年龄档计算会改哪些球员，只显示，不写入；
- `Write changes`：把当前预览逐条写回；需要时自动把会话升级为读写；
- `Start watching`：每 10 秒检查一次日期，月份前进一个月时重新预览；
- `Stop watching`：停止轮询；
- `Auto-write on month change`：月份前进时直接写入，不等待确认；
- `Log` 页：记录连接、读档、月份推进、写入结果和错误。

`Players` 页显示 UID、姓名、年龄、CA、PA；`Preview` 页显示旧 CA 和预计新 CA。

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
- 存档计数变化时判定为读档，只重置基线，不写；
- 月份没变时什么也不做；
- 月份前进正好一个月时重新计算计划；
- 日期倒退或一次跳过一个月时报错并停止监视；
- 开启自动写入时，写入失败会停止监视并显示原因；
- 关闭自动写入时，预览后停止监视，等用户按 `Write changes`。

写前会再读一次日期和存档计数；和预览时不一致就丢弃计划，要求重新预览。写入失败的球员不会重试，避免同一月份重复加 CA。

## 写入安全

- 连接默认只读，只有按 `Write changes` 或开启自动写入时才打开读写会话；
- 写入前比较日期和存档计数；
- Rust 在写入时重新确认 UID、旧 CA 和 PA；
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
    app.py         tkinter 界面
    __main__.py    python -m fm27 入口
  docs/boost.md    增长规则说明
  fm27_preview.py  直接脚本入口
  tests/           不需要游戏的单元测试
```

`bridge.py` 不包含 FM 读取逻辑；它只是 `src/bridge.rs` 的客户端。

## 测试

在仓库根目录：

```text
python -m unittest discover -s python/tests -t python
```

这些测试只验证增长规则、月份比较、协议封装和字段转换，不连接游戏。真正的读取和写入仍需要 FM27 正在运行。

## 常见错误

- `bridge not found`：先运行 `cargo build -p fm27-read --bin fm27-bridge`；
- `the club at 0x0 is not a club`：游戏通常还停在主菜单或没有继续存档，读档并继续后再按 `Connect`；
- `not connected`：先按 `Connect`；
- 写入失败 `expected CA`：预览后游戏里的 CA 变了，重新预览再写。
