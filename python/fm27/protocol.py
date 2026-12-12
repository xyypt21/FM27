"""一行 JSON 的请求编码和响应解码。

请求用 `cmd` 选择操作：

```text
{"cmd":"status"}
{"cmd":"players"}
{"cmd":"write_ca","changes":[{"player":{...},"new_ca":102}]}
```

响应固定是 `{"ok":true,"data":...}` 或 `{"ok":false,"error":"..."}`。这里只负责
形状和编解码，不启动进程；进程和命令方法在 `client.py`。
"""

from __future__ import annotations

import json


class BridgeError(RuntimeError):
    """桥返回错误、进程退出或响应无法解析时抛出。

    网页端和测试捕获它，写进日志或直接显示错误文本。
    """


def encode(cmd: str, **fields: object) -> str:
    """把一条命令编码成一行 JSON。

    Args:
        cmd: 命令名，例如 `"status"`、`"players"` 或 `"write_ca"`。
        **fields: 命令的其余字段，直接并入请求对象。

    Returns:
        不带换行的 JSON 字符串。
    """
    return json.dumps({"cmd": cmd, **fields}, ensure_ascii=False)


def decode(line: str) -> dict[str, object]:
    """解析桥返回的一行响应，返回其中的 `data`。

    Args:
        line: 一行 JSON 响应。

    Returns:
        响应里的 `data` 对象。

    Raises:
        BridgeError: 响应不是合法 JSON、`ok`/`data` 的形状不对，或桥返回
            `ok:false`。
    """
    try:
        answer = json.loads(line)
    except json.JSONDecodeError:
        answer = None
    if not isinstance(answer, dict):
        raise BridgeError(
            f"the bridge sent an unexpected response: {line.rstrip()}"
        )

    if answer.get("ok") is False:
        raise BridgeError(str(answer.get("error", "unknown bridge error")))
    data = answer.get("data") if answer.get("ok") is True else None
    if not isinstance(data, dict):
        raise BridgeError(
            f"the bridge sent an unexpected response: {line.rstrip()}"
        )
    return data
