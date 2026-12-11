# `fm27-bridge`

供 Python 等外部程序驱动的常驻 JSON 桥。读取和写入由同一 crate 的读取模块完成，桥负责连接、协议转换和进程循环。

`rust/` 本身就是一个二进制 crate：`src/bridge.rs` 负责连接、游戏状态、请求类型、三个命令、响应封装和主循环，内存读写与校验在 `src/ability.rs`，球员读取与 CA 写入在 `src/players.rs`，俱乐部、球队和名单展开在 `src/human.rs`。

桥从标准输入逐行读请求，向标准输出逐行写响应，每行一个 JSON 对象。

```text
Python
  │  subprocess + 一行 JSON
  ▼
fm27-bridge.exe（常驻）
  │  持有 Session
  ▼
游戏内存
```

## 运行

在 `rust/` 目录构建：

```text
cargo build
```

产物是 `rust/target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥进程启动时自动以只读方式建立会话，连接失败会直接退出，由调用方重新启动。每次 `write_ca` 前临时换成读写会话，写完再切回只读。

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

## 解析与响应

`bridge::parse` 把一行请求反序列化成 `Command`；失败时直接返回 `failure` 生成的 `ok:false` 响应，不再进入命令处理。

`success` 把命令返回的数据包成 `{"ok":true,"data":...}`；`failure` 把错误文本包成 `{"ok":false,"error":"..."}`。命令处理只返回数据或 `Result<Value, String>`，由这里统一加外层。

## 请求类型

```rust
pub(crate) enum Command {
    Status,
    Players,
    WriteCa { changes: Vec<CaChange> },
}

pub(crate) struct CaChange {
    pub(crate) player: Player,
    pub(crate) new_ca: u16,
}
```

`serde` 用 `cmd` 字段区分命令，`rename_all = "snake_case"` 把 `WriteCa` 映射成 JSON 里的 `write_ca`。每条写入带一份完整的球员读取结果，`player` 直接反序列化成 `players::Player`，`new_ca` 是调用方算好的目标 CA。

## 连接与状态

`connect` 以只读方式打开游戏，`connect_writable` 以读写方式打开；两者共用 `connect_with`，通过 `find_game(None)` 找到进程，再用 `Session::connect(process, ArraySource::ProfileFirst)` 读取 build layout。

`game_status` 一次读出日期和存档计数，放进 `GameStatus`。日期格式化成 `YYYY-MM-DD`；两项读不到时都是 `None`，不报错，因为桥需要继续轮询等待游戏加载存档。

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

`player` 的字段和 `players` 返回的一致，桥直接按 `Player` 反序列化后交给 `write_player_ability`。现在写入只用到 `address`、`kind` 和 PA，带上完整球员是为了以后增加字段时不用再改协议。每条写入都会拒绝高于 PA 的新 CA，写完再回读。单条失败只出现在 `failed` 里，不影响其他条目。整个命令本身始终返回 `ok:true`，调用方要检查 `failed`。命令开始时一定重新建立读写会话，批次结束后一定尝试切回只读；切回失败只记录到标准错误，不改变已经返回的写入结果。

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

协议解析和非法请求的行为有单元测试，在 `rust/` 目录运行：

```text
cargo test
```

真正的读取和写入需要游戏正在运行，由使用方自己验证。

## 代码结构

```text
src/main.rs          只调用 bridge::run_bridge()
src/bridge.rs        连接、状态、请求类型、命令、响应和主循环
src/ability.rs       内存读写、校验和年龄计算
src/players.rs       球员读取和 CA 写入
src/human.rs         训练经理 → 俱乐部 → 球队 → 球员
src/upstream.rs      上游私有代码副本
src/tests.rs         不需要游戏的协议和逻辑测试
```

`run_bridge` 是桥 crate 内的入口；会话保存在桥进程内，`Session` 不会跨进程传递。
