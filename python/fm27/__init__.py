"""`fm27-bridge.exe` 的最小 Python 客户端和命令行。

Python 负责启动桥、增长规则、月份监视和写入调度；Rust 负责读取名单和写回 CA。
两边通过标准输入输出上一行一个 JSON 通信，协议见 `rust/src/protocol.rs`。
桥同一时间只能由一个进程使用，重复启动会直接报错。

模块按职责拆分：

- `model.py`：不可变数据类，桥返回值和增长计划共用；
- `bridge.py`：桥进程的生命周期和 JSON 收发；
- `boost.py`：年龄档、PA 上限和增长计划；
- `monitor.py`：比较两次日期，判断月份前进或读档；
- `controller.py`：桥会话、增长计划、自动写入和月份监视；
- `table.py`：等宽文本表格；
- `output.py`：`Status` 和 `Player` 的终端文字；
- `watch.py`：`watch` 的定时循环和日志格式；
- `web.py`：本地网页端，页面、快照和后台监视；
- `cli.py`：参数解析、命令分发和一次性命令；
- `__main__.py`：`python -m fm27` 的入口。

一次完整的月份增长：

```text
命令行每 10 秒读 status
  → 日期前进一个月
  → 读 players（Rust 返回 Player）
  → boost.plan 生成 CaChange
  → 需要写入时临时升级为读写，写完切回只读
  → Bridge.write_ca 发送完整 Player + new_ca
  → Rust 复查 UID 和旧 CA、检查 PA、写入、回读
  → Python 记录写入人数
```

运行命令：

```text
python -m fm27 status
python -m fm27 players
python -m fm27 watch
python -m fm27.web
```

查看 API 文档：

```text
pip install pdoc
pdoc --docformat google fm27
```
"""
