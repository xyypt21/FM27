"""`fm27-bridge.exe` 的最小 Python 客户端和网页端。

Python 负责启动桥、增长规则、月份监视和写入调度；Rust 负责读取名单和写回 CA。
两边通过标准输入输出上一行一个 JSON 通信，协议见 `rust/src/protocol.rs`。
桥同一时间只能由一个进程使用，重复启动会直接报错。

模块按职责拆分：

- `records.py`：不可变数据类，桥返回值和增长计划共用；
- `protocol.py`：一行 JSON 的请求编码和响应解码；
- `client.py`：桥进程的生命周期和 JSON 收发；
- `growth.py`：年龄档、EPA/ECA、rate 和增长计划；
- `monitor.py`：比较两次日期，判断月份前进或读档；
- `bridge_session.py`：桥会话：懒启动、读取、计划和写入；
- `controller.py`：月份状态机：等待、重读和写入时机；
- `config.py`：增长参数和阵型的读取、校验和保存；
- `page.py`：页面快照、日志和渲染；
- `web.py`：本地网页端，HTTP、后台监视和组装；
- `main.py`：启动网页端并打开浏览器；
- `__main__.py`：`python -m fm27` 的入口。

一次完整的月份增长：

```text
网页端每 10 秒读 status
  → 日期前进一个月
  → 读 players（Rust 返回 Player）
  → growth.rate 填好上限、EPA 和 ECA
  → growth.plan 生成 CaChange
  → 需要写入时临时升级为读写，写完切回只读
  → Bridge.write_ca 发送完整 Player + new_ca
  → Rust 复查 UID 和旧 CA、检查 PA、写入、回读
  → Python 记录写入人数
```

运行命令：

```text
python -m fm27.main
python -m fm27
python -m fm27.web
```

查看 API 文档：

```text
pip install pdoc
pdoc --docformat google fm27
```
"""
