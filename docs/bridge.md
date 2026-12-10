# `bridge.rs`

供 Python 等外部程序驱动的常驻 JSON 桥。读取和写入仍然全部由 `fm27-read` 完成，桥只做协议转换。

桥的实现放在库里的 `src/bridge.rs`，启动入口是 `src/bin/fm27-bridge.rs`；两者在同一个 crate 内，所以桥不需要为了调用私有函数再开一层公开 API。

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
cargo build -p fm27-read --bin fm27-bridge
```

产物是 `target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥启动时不连接，收到 `connect` 才建立会话。

## 请求与响应

每个请求用 `cmd` 选择操作：

```json
{"cmd":"connect","writable":true}
{"cmd":"status"}
{"cmd":"players"}
{"cmd":"plan","delta":2,"ages":{"growth_age":23,"ninety_age":21,"eighty_age":19,"seventy_age":17}}
{"cmd":"boost","delta":2,"ages":{"growth_age":23,"ninety_age":21,"eighty_age":19,"seventy_age":17}}
{"cmd":"write_ca","changes":[{"uid":33082938,"address":123456,"ca":132,"new_ca":134}]}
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
{"cmd":"connect","writable":false}
```

省略 `writable` 时为 `true`。成功后会替换已有的会话，并返回和 `status` 相同的数据。只做预览和查看时传 `writable:false`，桥只能读。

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
      "age": 245,
      "current_ability": 132,
      "potential_ability": 142
    }
  ]
}
```

`address` 只在当前游戏进程内有效，写回 CA 时原样传回。`age` 是十分之一年，`245` 表示 24.5 岁。

### `plan`

按年龄档位计算这一轮会改哪些球员，不写入：

```json
{
  "changes": [
    {
      "uid": 33082938,
      "name": "Adam Markhiev",
      "address": 123456,
      "age": 245,
      "current_ability": 132,
      "new_ca": 134,
      "potential_ability": 142
    }
  ]
}
```

规则和 `fm27-month-ca` 相同：`delta` 是 `1..=200`；四个年龄档都在 `1..=100` 岁，且满足 `seventy <= eighty <= ninety <= growth`；CA 不超过 PA 的固定比例。已经到上限的球员不会出现在结果里。

### `boost`

按同样的参数直接写入，返回实际改动的球员数：

```json
{"changed":53}
```

写入使用库里的 `boost_human_team_abilities`。需要 `connect` 时 `writable:true`；只读会话返回错误。写失败直接返回错误，不重试。

### `write_ca`

逐条写回调用方自己保存的计划：

```json
{
  "written":[{"uid":33082938,"new_ca":134}],
  "failed":[{"uid":1,"reason":"player object 0x...: expected UID 1, found 2"}]
}
```

每条写入都会重新确认地址上的 UID 和旧 CA，写完再回读。单条失败只出现在 `failed` 里，不影响其他条目。整个命令本身始终返回 `ok:true`，调用方要检查 `failed`。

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
changes = bridge.call("plan", delta=2, ages={
    "growth_age": 23,
    "ninety_age": 21,
    "eighty_age": 19,
    "seventy_age": 17,
})["changes"]
bridge.close()
```

Windows 下用 `pythonw.exe` 启动界面时，`subprocess.Popen` 要加 `creationflags=0x08000000`（`CREATE_NO_WINDOW`），否则会闪出控制台窗口。

## 生命周期与安全

会话只存在于桥进程里。游戏退出、读档切换或进程重启后，读取会返回错误；调用方重新发一次 `connect` 即可。`status` 不会自动重连。

`write_ca` 的 UID 和旧 CA 校验能避免把计划写到错误的人身上，但不能防止两个桥同时写同一名球员。需要长期运行时，应由界面保证只启动一个桥进程。

桥只做定向读取和 CA 写入，不扫描俱乐部总表、球员总表或插件内存。`address` 不能脱离本桥使用，它只是当前进程里的对象地址。

## 测试

协议解析和未连接时的行为有单元测试：

```text
cargo test -p fm27-read bridge
```

真正的读取和写入需要游戏正在运行，由使用方自己验证。

## 代码结构

```text
src/bridge.rs            请求解析、命令分发、JSON 响应
src/bridge/tests.rs      不需要游戏的协议测试
src/bin/fm27-bridge.rs   只调用 run_bridge()
```

`run_bridge` 是库里唯一的桥入口；会话保存在桥进程内，`Session` 不会跨进程传递。
