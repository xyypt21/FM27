# 桥客户端 `bridge.py`

`bridge.py` 是 `rust/crates/fm27-bridge` 的 Python 客户端：启动 `fm27-bridge.exe`，按行发送 JSON，按行读回 JSON。它不含任何 FM 读取逻辑，协议本身见 [../../rust/docs/bridge.md](../../rust/docs/bridge.md)。

## `BridgeError`

桥返回 `ok:false`、进程退出、管道读写失败或响应格式不对时，统一抛 `BridgeError`。CLI 捕获它，写进日志并打印错误。

## `default_bridge_path`

```python
def default_bridge_path() -> Path
```

优先级：

1. 程序同目录的 `fm27-bridge.exe`；
2. 仓库根目录的 `rust/target/debug/fm27-bridge.exe`。

程序目录在打包后取 `sys.executable` 的目录，否则取启动脚本 `sys.argv[0]` 的目录。仓库根目录按 `bridge.py` 的位置向上两级计算，所以从任意工作目录启动都能找到构建产物。

## `Bridge.start`

```python
@classmethod
def start(cls) -> "Bridge"
```

固定使用 `default_bridge_path()`，不支持传入路径。路径不存在时直接抛：

```text
bridge not found at <path>; run `cargo build -p fm27-bridge` first
```

在 Windows 上用 `CREATE_NO_WINDOW` 启动，避免弹出控制台窗口；标准输入输出都用 UTF-8 文本模式，`bufsize=1` 保证按行刷新。

## `Bridge.call`

```python
def call(self, cmd: str, **fields: object) -> dict[str, object]
```

这是唯一的收发入口，所有命令都经过它：

1. 加锁，保证同一时间只有一条请求；
2. 已经调用过 `close()` 时直接报错；
3. 把 `{"cmd": cmd, **fields}` 序列化成一行，写入标准输入并刷新；
4. 读一行标准输出；读不到内容说明桥不可用；
5. 解析 JSON，只接受 `{"ok": true, "data": {...}}` 和 `{"ok": false, "error": "..."}` 两种对象；
6. `ok` 为真时返回 `data`，为假时抛出桥给出的 `error`，其他形状一律报错。

因为现有三个命令的 `data` 都是对象，`call` 直接返回 `dict`；`status`、`players` 和 `write_ca` 不再各自检查响应形状。

可能抛出的错误只有四类：

- `the bridge is closed`：已经调用过 `close()`；
- `the bridge is not available: ...`：桥进程已退出、管道读写失败，或读到空响应；
- `the bridge sent an unexpected response: ...`：不是合法 JSON，`ok` 不是布尔值，或 `ok:true` 时 `data` 不是对象；
- 桥返回的 `error` 文本：`ok:false` 时命令本身失败。

`status` 是查询：桥启动后会话一直存在，正常时返回 `ok:true`，`data` 里带 `game_date` 和 `loads`。桥进程退出或连接失败时会表现为 `the bridge is not available`。

## 命令方法

### `status`

```python
def status(self) -> Status
```

查询当前游戏日期和存档数。桥进程启动时会自动以只读方式连接游戏，所以 CLI 不需要再发连接命令。

这不是探活：桥不会检查游戏进程是否还在。游戏在连接后退出时，桥仍可能返回旧的会话，日期和存档数变成 `None`。

### `players`

```python
def players(self) -> tuple[Player, ...]
```

读取人类经理控制的所有球队的球员，转成 `Player` 元组。读取失败时抛 `BridgeError`。

### `write_ca`

```python
def write_ca(self, changes: Iterable[Change]) -> WriteResult
```

把每条 `Change` 转成桥要求的格式：

```json
{
  "player": {
    "uid": 1,
    "name": "A B",
    "address": 4096,
    "kind": 0,
    "age": 245,
    "current_ability": 100,
    "potential_ability": 120
  },
  "new_ca": 102
}
```

整条命令成功时返回 `WriteResult`，单条失败放在 `failed` 里，不会抛异常；只有协议层失败才抛 `BridgeError`。桥在写入前会自动把只读会话替换成读写会话，Python 不需要单独发连接命令。

### `close`

```python
def close(self) -> None
```

关闭标准输入，最多等 2 秒；超时就 `kill()` 再等 2 秒，最后关闭标准输入输出。可以重复调用，第二次直接返回。CLI 在断线重连和 `watch` 停止时调用它。

## 示例

```python
from fm27.bridge import Bridge

bridge = Bridge.start()
status = bridge.status()
players = bridge.players()
bridge.close()
```

`Bridge` 内部有锁，但设计上仍由 CLI 单线程串行调用；不要在一个请求还没返回时从另一个线程发第二条。
