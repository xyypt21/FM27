# `fm27-bridge`

供 Python 等外部程序驱动的常驻 JSON 桥。读取和写入由同一 crate 的读取模块完成，桥只做协议转换。

`crates/fm27-bridge` 既是二进制也是全部读取逻辑所在的 crate：`src/bridge.rs` 保留主循环、命令分发和响应封装，请求类型在 `src/command.rs`，`status`、`players` 和 `write_ca` 的处理集中在 `src/handlers.rs`，连接和 CA 写入在 `src/core.rs`，球队和球员读取在 `club.rs`、`human.rs`、`teams.rs`、`players.rs`。

桥从标准输入逐行读请求，向标准输出逐行写响应，每行一个 JSON 对象。

```text
Python
  │  subprocess + 一行 JSON
  ▼
fm27-bridge.exe（常驻）
  │  持有 Option<Session>
  ▼
游戏内存
```

## 运行

在 `rust/` 目录构建：

```text
cargo build -p fm27-bridge
```

产物是 `rust/target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥进程启动时自动以只读方式建立会话，连接失败会直接退出，由调用方重新启动。

## 请求与响应

每个请求用 `cmd` 选择操作：

```json
{"cmd":"status"}
{"cmd":"players"}
{"cmd":"write_ca","changes":[{"player":{"uid":33082938,"name":"Adam Markhiev","address":123456,"kind":0,"age":245,"current_ability":132,"potential_ability":142},"new_ca":134}]}
```

每个响应固定是：

```json
{"ok":true,"data":...}
{"ok":false,"error":"..."}
```

请求不是合法 JSON、`cmd` 未知或字段缺失时返回 `ok:false`，桥继续等待下一行。空行直接忽略。

## 命令

### `status`

返回当前游戏状态：

```json
{"game_date":"2026-07-13","loads":3}
{"game_date":null,"loads":null}
```

`game_date` 和 `loads` 读不到时是 `null`。调用方可以每几秒调用一次，用来刷新状态和判断读档。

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

`address` 只在当前游戏进程内有效，写回 CA 时原样传回。`kind` 是人员区块偏移：`0` 是普通球员，`248`（`0xF8`）是球员兼教练；灰人没有真实能力字段，`players` 不会返回。`age` 是十分之一年，`245` 表示 24.5 岁。增长规则不经过桥，Python 用这些字段自己算 `new_ca`，见 [../../python/docs/boost.md](../../python/docs/boost.md)。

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

### 退出

桥没有单独的退出命令。关闭标准输入后，读取循环结束，进程退出。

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
            self._process.stdin.close()
            self._process.wait(timeout=2)
        except Exception:
            self._process.kill()
```

用法：

```python
bridge = Bridge("rust/target/debug/fm27-bridge.exe")
print(bridge.call("status"))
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

Python 端的 `Bridge` 在 Windows 下用 `creationflags=0x08000000`（`CREATE_NO_WINDOW`）启动桥，避免闪出控制台窗口。

## 生命周期与安全

会话只存在于桥进程里。游戏退出、读档切换或进程重启后，读取会返回错误；调用方关闭并重新启动桥进程即可。`status` 不会自动重连。

`write_ca` 每次写入前会检查新 CA 是否高于 PA，写完再回读。但它不能防止两个桥同时写同一名球员。需要长期运行时，应由调用方保证只启动一个桥进程。

桥只做定向读取和 CA 写入，不扫描俱乐部总表、球员总表或插件内存。`address` 不能脱离本桥使用，它只是当前进程里的对象地址。

## 测试

协议解析和未连接时的行为有单元测试，在 `rust/` 目录运行：

```text
cargo test -p fm27-bridge
```

真正的读取和写入需要游戏正在运行，由使用方自己验证。

## 代码结构

```text
crates/fm27-bridge/src/main.rs          只调用 bridge::run_bridge()
crates/fm27-bridge/src/bridge.rs        主循环、命令分发和响应封装
crates/fm27-bridge/src/command.rs       请求和 CA 写入的协议类型
crates/fm27-bridge/src/handlers.rs      status、players 和 write_ca
crates/fm27-bridge/src/core.rs          连接、状态、底层读写和 CA 写入
crates/fm27-bridge/src/club.rs          训练经理 → 主控俱乐部
crates/fm27-bridge/src/human.rs         受控球队和球员
crates/fm27-bridge/src/teams.rs         球队列表和关联球队
crates/fm27-bridge/src/players.rs       单个球员字段
crates/fm27-bridge/src/upstream.rs      上游私有代码副本
crates/fm27-bridge/src/read_tests.rs    读取与写入公共逻辑的测试
crates/fm27-bridge/src/tests.rs         不需要游戏的协议测试
```

`run_bridge` 是桥 crate 内的入口；会话保存在桥进程内，`Session` 不会跨进程传递。
