# Python 代码文档

本目录按模块说明 `python/fm27` 的实现。Rust 侧只负责读名单和写 CA，Python 负责启动桥、增长规则、月份监视和命令行。

```text
cli.py
  ├─ controller.py ─ 桥会话、预览、自动写入和月份监视
  │   ├─ bridge.py ── 启动 fm27-bridge.exe，收发一行 JSON
  │   │                 └─ 进程内持有 Session，读写游戏内存
  │   ├─ boost.py ─── 按年龄档和 PA 比例算出 Change
  │   ├─ monitor.py ─ 比较两次日期，判断月份前进或读档
  │   └─ model.py ─── 上述模块共用的数据类
  └─ 表格和日志输出
```

| 文件 | 文档 | 作用 |
| --- | --- | --- |
| `model.py` | [model.md](model.md) | 状态、球员、观察、计划和写入结果的数据类 |
| `bridge.py` | [bridge.md](bridge.md) | 桥进程的生命周期、JSON 协议和客户端方法 |
| `boost.py` | [boost.md](boost.md) | 年龄档、PA 上限和增长计划 |
| `monitor.py` | [monitor.md](monitor.md) | 月份差、读档判断和日期错误 |
| `controller.py` | [controller.md](controller.md) | 桥会话、预览、自动写入和月份监视 |
| `cli.py` | [cli.md](cli.md) | `status`、`players`、`preview`、`watch` 和命令行输出 |
| `__init__.py` | 本文“入口” | 包标记，只有一句说明 |
| `__main__.py` | 本文“入口” | `python -m fm27` 的入口 |

## 入口

`python/fm27/__init__.py` 只声明这个包是“供 Python 命令行驱动 `fm27-bridge.exe` 的最小客户端”，不放运行逻辑。

`python/fm27/__main__.py` 在作为模块执行时调用 `cli.main()`；不带子命令时只打印帮助。

## 数据流

一次完整的月份增长：

```text
命令行每 10 秒读 status
  → 日期前进一个月
  → 读 players（Rust 返回 Player）
  → boost.plan 生成 Change
  → 需要写入时临时升级为读写，写完切回只读
  → Bridge.write_ca 发送完整 Player + new_ca
  → Rust 检查 PA、写入、回读
  → 命令行清空预览并重新读球员
```

以上流程由 `controller.Controller.tick` 驱动，`cli.py watch` 只负责显示回调和定时调度。

## 测试

在仓库根目录运行：

```text
python -m unittest discover -s python/tests -t python
```

测试不连接游戏，只覆盖增长规则、月份比较、协议封装、字段转换、命令行输出和控制器状态机。
