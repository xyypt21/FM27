# FM27 Python 预览界面

这一步只实现只读预览：连接游戏、读取名单、按参数计算下一个月会加多少 CA，不写入任何内存。

```text
Python GUI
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

- `Connect`：以只读方式连接游戏，读取状态、名单，并自动做一次预览；
- `Disconnect`：关闭桥进程，清空表格；
- `Refresh status`：只刷新日期、存档计数和写权限；
- `Load players`：重新读取人类经理控制的所有球队球员；
- `Preview CA`：按 `Delta` 和四个年龄档计算会改哪些球员，只在表格里显示，不写入；
- `Players` 页：UID、姓名、年龄、CA、PA；
- `Preview` 页：UID、姓名、年龄、旧 CA、预计新 CA、PA。

默认参数：

```text
Delta       1
Growth age  24
90% age     22
80% age     20
70% age     18
```

年龄显示为一位小数，例如 `24.5`；桥返回的原始值是十分之一年。

## 错误处理

- 游戏没启动、没加载存档、桥还没构建时，弹窗提示错误，不会修改游戏；
- 只读连接即使误触也不会写入；这一步没有任何写入按钮；
- 关闭窗口时会发送 `quit`，超时后强制结束桥进程。

## 代码结构

```text
python/
  fm27/
    bridge.py      启动桥、发送 JSON、解析响应
    model.py       Status、Player、Change
    app.py         tkinter 界面
    __main__.py    python -m fm27 入口
  fm27_preview.py  直接脚本入口
  tests/           纯 Python 单元测试，不需要游戏
```

`bridge.py` 不包含 FM 读取逻辑；它只是 `src/bridge.rs` 的客户端。

## 测试

在仓库根目录：

```text
python -m unittest discover -s python/tests -t python
```

这些测试只验证协议封装和字段转换，不连接游戏。真正的读取仍需要 FM27 正在运行。
