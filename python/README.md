# FM27 Python 命令行

Python 端负责增长规则、月份监视和写入调度。Rust 只负责读取名单和写回 CA。

```text
Python CLI
  ├─ boost.py        年龄档、PA 比例、计划
  ├─ monitor.py      月份和读档判断
  │  subprocess + 一行 JSON
  ▼
rust/target/debug/fm27-bridge.exe
  │
  ▼
游戏内存
```

## 先构建桥

在 `rust/` 目录：

```text
cargo build
```

成功后优先使用程序同目录的 `fm27-bridge.exe`，没有时使用仓库的 `rust/target/debug/fm27-bridge.exe`。

## 命令

在 `python/` 目录下运行：

```text
python -m fm27 status
python -m fm27 players
python -m fm27 preview
python -m fm27 watch
```

各命令的作用：

- `status`：只读一次游戏日期和存档计数，打印后退出；
- `players`：读取主控球队球员，按年龄排序打印 UID、姓名、年龄、CA 和 PA；
- `preview`：读取球员并打印下一个月会加 CA 的名单，不写入；
- `watch`：每 10 秒检查一次日期，月份前进时自动写入，按 `Ctrl+C` 停止。

不带子命令或使用 `--help` 时打印帮助。

需要 Python 3.10 以上；只使用标准库，不需要安装第三方包。

## 增长参数

`preview` 和 `watch` 接受同一组参数：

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

参数校验和增长规则完全一致，规则和边界见 `boost.py` 的模块 docstring。

## 增长规则

规则在 `python/fm27/boost.py`，细节见该文件的模块 docstring。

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
- 写入失败会记录错误并继续监视。

写前会再读一次日期和存档计数；和预览时不一致就丢弃计划，要求重新预览。写入失败的球员不会重试，避免同一月份重复加 CA。

## 写入安全

- 桥启动时自动以只读方式连接，只在写入 CA 时临时切换成读写会话，写完再切回只读；
- 写入前比较日期和存档计数；
- Rust 在写入时重新读取 PA，拒绝高于 PA 的新 CA；
- 写入后回读确认；
- 单条失败会写进日志，不会静默跳过。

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
    __main__.py    python -m fm27 入口
  tests/          不需要游戏的单元测试
```

`bridge.py` 不包含 FM 读取逻辑；它只是 `rust/src/protocol.rs` 的客户端。`cli.py watch` 使用 `controller.py` 的月份状态机，增长规则只在 `boost.py` 里实现一份。

## 依赖顺序

模块之间的 `import` 关系是单向的：

```text
__main__.py
  └─ cli.py
       ├─ bridge.py ──► model.py
       ├─ boost.py ───► model.py
       ├─ monitor.py ─► model.py
       └─ controller.py
            ├─ bridge.py ──► model.py
            ├─ boost.py ───► model.py
            ├─ monitor.py ─► model.py
            └─ model.py
```

`model.py` 不依赖本包的其他模块，是最底层的数据类。`bridge.py`、`boost.py` 和 `monitor.py` 都只依赖 `model.py`。`controller.py` 再组合这三个模块，负责状态机。`cli.py` 依赖 `controller.py`、`bridge.py` 和 `boost.py`，只处理参数、输出和定时。

## 推荐阅读顺序

1. `__init__.py`：包总览、模块职责和一次月份增长的数据流；
2. `model.py`：`Status`、`Player`、`Change`、`Observation` 和写入结果；
3. `bridge.py`：桥进程的生命周期、JSON 收发和协议错误；
4. `boost.py`：年龄档、PA 上限和增长计划；
5. `monitor.py`：比较两次观察，判断月份前进或读档；
6. `controller.py`：桥会话、预览、自动写入和月份状态机；
7. `cli.py`：`status`、`players`、`preview`、`watch` 和终端输出；
8. `__main__.py`：`python -m fm27` 的入口。

每个文件顶部的 docstring 就是这个模块的说明；类和函数的细节用 pdoc 查看。

## 查看 API 文档

文档直接写在源码里：模块顶部说明职责、流程和边界；类和函数用 Google 风格列出参数、返回值和异常。生成并在浏览器里打开：

```text
pip install pdoc
pdoc --docformat google fm27
```

也可以用标准库的 `python -m pydoc fm27` 快速查看纯文本版本。`pdoc` 只是开发时的文档工具，运行时仍然只使用标准库。

## 测试

在仓库根目录：

```text
python -m unittest discover -s python/tests -t python
```

这些测试只验证增长规则、月份比较、协议封装、字段转换、命令行输出和控制器状态机，不连接游戏。真正的读取和写入仍需要 FM27 正在运行。

## 常见错误

- `bridge not found`：先运行 `cargo build`；
- `the club at 0x0 is not a club`：游戏通常还停在主菜单或没有继续存档，读档并继续后重新运行命令；
- `the bridge is not running`：`watch` 会每 10 秒自动重试。
