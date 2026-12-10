# 桥客户端 `bridge.py`

`bridge.py` 是 `crates/fm27-bridge` 的 Python 客户端：启动 `fm27-bridge.exe`，按行发送 JSON，按行读回 JSON。它不含任何 FM 读取逻辑，协议本身见 [../../docs/bridge.md](../../docs/bridge.md)。

## `BridgeError`

桥返回 `ok:false`、进程退出、管道读写失败或响应格式不对时，统一抛 `BridgeError`。界面捕获它，写进日志并弹出错误框。

## `default_bridge_path`

```python
def default_bridge_path() -> Path
```

优先级：

1. 程序同目录的 `fm27-bridge.exe`；
2. 仓库根目录的 `target/debug/fm27-bridge.exe`。

程序目录在打包后取 `sys.executable` 的目录，否则取启动脚本 `sys.argv[0]` 的目录。仓库根目录按 `bridge.py` 的位置向上两级计算，所以从任意工作目录启动都能找到构建产物。

## `Bridge.start`

```python
@classmethod
def start(cls, executable: str | Path | None = None) -> "Bridge"
```

传入路径时用传入的 `executable`，否则用 `default_bridge_path()`。路径不存在时直接抛：

```text
bridge not found at <path>; run `cargo build -p fm27-bridge` first
```

在 Windows 上用 `CREATE_NO_WINDOW` 启动，避免弹出控制台窗口；标准输入输出都用 UTF-8 文本模式，`bufsize=1` 保证按行刷新。

## `Bridge.call`

```python
def call(self, cmd: str, **fields: object) -> object
```

这是唯一的收发入口，所有命令都经过它：

1. 加锁，保证同一时间只有一条请求；
2. 检查桥是否已关闭、进程是否已退出；
3. 把 `{"cmd": cmd, **fields}` 序列化成一行，写入标准输入并刷新；
4. 读一行标准输出并解析成 JSON；
5. 检查响应是对象、带 `ok` 字段且为真；
6. 返回 `data`。

可能抛出的错误：

- `the bridge is closed`：已经调用过 `close()`；
- `the bridge process has exited`：桥进程自己退出了；
- `could not talk to the bridge: ...`：管道读写失败；
- `the bridge closed the connection`：读到了空行；
- `invalid bridge response: ...`：返回的不是合法 JSON；
- `unexpected bridge response: ...`：不是带 `ok` 的对象；
- 桥返回的 `error` 文本：命令本身失败。

`status` 在未连接时返回的是 `ok:true` 加 `data.connected:false`，所以 `call` 不会抛错；`players` 和 `write_ca` 在未连接时才返回 `ok:false`。

## 命令方法

### `connect`

```python
def connect(self, writable: bool = False) -> Status
```

发送 `connect`，默认建立只读会话。只有准备写 CA 时才传 `writable=True`，桥会把当前会话替换成可写会话。成功后返回 `Status`。

### `status`

```python
def status(self) -> Status
```

查询桥里的会话状态，不需要先 `connect`。未连接时返回 `connected=False`。

这是查询，不是探活：桥只回答“我有没有会话”，不会检查游戏进程是否还在。游戏在连接后退出时，桥仍可能回答 `connected=True`，只是日期和存档数变成 `None`。

### `players`

```python
def players(self) -> tuple[Player, ...]
```

读取人类经理控制的所有球队的球员，转成 `Player` 元组。未连接或读取失败时抛 `BridgeError`。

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

整条命令成功时返回 `WriteResult`，单条失败放在 `failed` 里，不会抛异常；只有协议层失败才抛 `BridgeError`。

### `close`

```python
def close(self) -> None
```

先发 `quit`，最多等 2 秒；超时就 `kill()` 再等 2 秒，最后关闭标准输入输出。可以重复调用，第二次直接返回。界面在断线重连和关闭窗口时调用它。

## 示例

```python
from fm27.bridge import Bridge

bridge = Bridge.start("target/debug/fm27-bridge.exe")
status = bridge.connect(writable=False)
players = bridge.players()
bridge.close()
```

`Bridge` 内部有锁，但设计上仍由界面单线程串行调用；不要在一个请求还没返回时从另一个线程发第二条。
