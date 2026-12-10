# `fm27-bridge`

供 Python 等外部程序驱动的常驻 JSON 桥。读取和写入仍然全部由 `fm27-read` 完成，桥只做协议转换。

桥是独立 crate `crates/fm27-bridge`：`src/bridge.rs` 只保留主循环和命令分发，请求解析在 `src/command.rs`，名单、状态和写入分别放在 `src/players.rs`、`src/status.rs`、`src/ca.rs`。它只依赖 `fm27-read` 的公开 API 和 `serde` / `serde_json`。

桥从标准输入逐行读请求，向标准输出逐行写响应，每行一个 JSON 对象。

```text
Python
  │  subprocess + 一行 JSON
  ▼
fm27-bridge.exe（常驻）
  │  持有 Option<Session>
  ▼
fm27-read
```

## 运行

在仓库根目录构建：

```text
cargo build -p fm27-bridge
```

产物是 `target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥启动时不连接，收到 `connect` 才建立会话。

## 请求与响应

每个请求用 `cmd` 选择操作：

```json
{"cmd":"connect","writable":true}
{"cmd":"status"}
{"cmd":"players"}
{"cmd":"write_ca","changes":[{"player":{"uid":33082938,"name":"Adam Markhiev","address":123456,"kind":0,"age":245,"current_ability":132,"potential_ability":142},"new_ca":134}]}
{"cmd":"quit"}
```

每个响应固定是：

```json
{"ok":true,"data":...}
{"ok":false,"error":"..."}
```

请求不是合法 JSON、`cmd` 未知或字段缺失时返回 `ok:false`，桥继续等待下一行。空行直接忽略。

## 命令

### `connect`

```json
{"cmd":"connect"}
{"cmd":"connect","writable":true}
```

省略 `writable` 时为 `false`，桥以只读方式打开。预览、查看和月份监视都用这个默认值；只有准备写回 CA 时才传 `writable:true`，桥会替换成可写会话。成功后返回和 `status` 相同的数据。

### `status`

返回当前连接状态，不需要先 `connect`：

```json
{"connected":false}
{"connected":true,"game_date":"2026-07-13","loads":3,"writable":false}
```

`game_date` 和 `loads` 读不到时是 `null`。界面可以每几秒调用一次，用来刷新状态栏和判断读档。

### `players`

读取人类经理控制的所有球队的球员，每名球员按 UID 只出现一次：

```json
{
  "players": [
    {
      "uid": 33082938,
      "name": "Adam Markhiev",
      "address": 123456,
      "kind": 0,
      "age": 245,
      "current_ability": 132,
      "potential_ability": 142
    }
  ]
}
```

`address` 只在当前游戏进程内有效，写回 CA 时原样传回。`kind` 是人员区块偏移：`0` 是普通球员，`248`（`0xF8`）是球员兼教练；灰人没有真实能力字段，`players` 不会返回。`age` 是十分之一年，`245` 表示 24.5 岁。增长规则不经过桥，Python 用这些字段自己算 `new_ca`，见 [../python/docs/boost.md](../python/docs/boost.md)。

### `write_ca`

逐条写回调用方自己保存的计划，每条带一份完整的球员读取结果：

```json
{
  "cmd": "write_ca",
  "changes": [
    {
      "player": {
        "uid": 33082938,
        "name": "Adam Markhiev",
        "address": 123456,
        "kind": 0,
        "age": 245,
        "current_ability": 132,
        "potential_ability": 142
      },
      "new_ca": 134
    }
  ]
}
```

响应：

```json
{
  "written":[{"uid":33082938,"new_ca":134}],
  "failed":[{"uid":1,"reason":"player 1: new CA 205 is higher than PA 180"}]
}
```

`player` 的字段和 `players` 返回的一致，桥直接按 `Player` 反序列化后交给 `write_player_ability`。现在写入只用到 `address`、`kind` 和 PA，带上完整球员是为了以后增加字段时不用再改协议。每条写入都会拒绝高于 PA 的新 CA，写完再回读。单条失败只出现在 `failed` 里，不影响其他条目。整个命令本身始终返回 `ok:true`，调用方要检查 `failed`。

### `quit`

返回 `{"ok":true,"data":null}` 后退出。关闭标准输入也会退出。

## Python 调用

一个最小的客户端：

```python
import json
import subprocess

class Bridge:
    def __init__(self, executable):
        self._process = subprocess.Popen(
            [str(executable)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            bufsize=1,
        )

    def call(self, cmd, **fields):
        request = json.dumps({"cmd": cmd, **fields}, ensure_ascii=False)
        self._process.stdin.write(request + "\n")
        self._process.stdin.flush()
        answer = json.loads(self._process.stdout.readline())
        if not answer["ok"]:
            raise RuntimeError(answer["error"])
        return answer["data"]

    def close(self):
        try:
            self.call("quit")
            self._process.wait(timeout=2)
        except Exception:
            self._process.kill()
```

用法：

```python
bridge = Bridge("target/debug/fm27-bridge.exe")
print(bridge.call("status"))
bridge.call("connect", writable=True)
players = bridge.call("players")["players"]
bridge.call("write_ca", changes=[
    {
        "player": {
            "uid": 33082938,
            "name": "Adam Markhiev",
            "address": 123456,
            "kind": 0,
            "age": 245,
            "current_ability": 132,
            "potential_ability": 142,
        },
        "new_ca": 134,
    },
])
bridge.close()
```

Windows 下用 `pythonw.exe` 启动界面时，`subprocess.Popen` 要加 `creationflags=0x08000000`（`CREATE_NO_WINDOW`），否则会闪出控制台窗口。

## 生命周期与安全

会话只存在于桥进程里。游戏退出、读档切换或进程重启后，读取会返回错误；调用方重新发一次 `connect` 即可。`status` 不会自动重连。

`write_ca` 的 UID、旧 CA 和 PA 校验能避免把计划写到错误的人身上，但不能防止两个桥同时写同一名球员。需要长期运行时，应由界面保证只启动一个桥进程。

桥只做定向读取和 CA 写入，不扫描俱乐部总表、球员总表或插件内存。`address` 不能脱离本桥使用，它只是当前进程里的对象地址。

## 测试

协议解析和未连接时的行为有单元测试：

```text
cargo test -p fm27-bridge
```

真正的读取和写入需要游戏正在运行，由使用方自己验证。

## 代码结构

```text
crates/fm27-bridge/src/bridge.rs        主循环和命令分发
crates/fm27-bridge/src/command.rs       请求和 CA 写入的协议类型
crates/fm27-bridge/src/players.rs       players 命令
crates/fm27-bridge/src/status.rs        status 命令
crates/fm27-bridge/src/ca.rs            write_ca 命令
crates/fm27-bridge/src/response.rs      成功和失败响应
crates/fm27-bridge/src/tests.rs         不需要游戏的协议测试
crates/fm27-bridge/src/main.rs          只调用 bridge::run_bridge()
```

`run_bridge` 是桥 crate 内的入口；会话保存在桥进程内，`Session` 不会跨进程传递。
