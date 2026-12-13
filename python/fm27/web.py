"""本地网页端：状态、增长预览和日志，后台自动监视月份。

一个进程同时做两件事：后台线程按 `Controller` 的轮询间隔检查月份并写入，
HTTP 服务把 `page.html` 和当前快照发给浏览器。页面每 2 秒轮询一次，不做
SSE 或 WebSocket。快照和渲染在 `page.py`，这里只负责 HTTP、轮询和组装。

启动：

```text
python -m fm27.web
```

默认只监听 `127.0.0.1:8765`，不对外网开放。端口不允许复用，第二个实例会直接
绑定失败。写入规则、月份状态机仍由 `controller.py` 负责，这里只维护快照。
"""

from __future__ import annotations

import json
import threading
from collections.abc import Callable
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from .config import Config, config_path
from .controller import POLL_INTERVAL_MS, Controller
from .page import State

HOST = "127.0.0.1"
PORT = 8765


class _Server(ThreadingHTTPServer):
    """禁止端口复用，第二个实例必须绑定失败，不能和第一个抢请求。"""

    allow_reuse_address = False

    def __init__(self, state: State, controller: Controller) -> None:
        """绑定端口并保存页面快照和控制器。

        Args:
            state: 页面快照和当前增长参数。
            controller: 后台监视使用的控制器。
        """
        super().__init__((HOST, PORT), _Handler)
        self.state = state
        self.controller = controller


def watch(
    controller: Controller,
    state: State,
    stop: threading.Event,
    shutdown: Callable[[], None],
) -> None:
    """后台监视循环；出错时记录日志并停止 HTTP 服务。

    Args:
        controller: 每轮检查月份并写入的控制器。
        state: 接收状态、预览和日志的页面快照。
        stop: 停止轮询的事件。
        shutdown: 出错时关闭 HTTP 服务的回调。
    """
    try:
        while not stop.is_set():
            status = controller.tick()
            changes, lines, sells = controller.report(status)
            state.publish(status, changes, lines, sells)
            stop.wait(POLL_INTERVAL_MS / 1000)
    except Exception as error:  # noqa: BLE001 - 后台线程出错只记录并停止
        state.log(f"watch error: {error}")
        stop.set()
        shutdown()


class _Handler(BaseHTTPRequestHandler):
    """处理页面、快照和配置更新，并关闭默认的每请求访问日志。"""

    def log_message(self, format: str, *args: object) -> None:
        """忽略请求日志。"""
        del format, args

    def do_GET(self) -> None:
        """返回页面或当前快照。"""
        state = self.server.state
        if self.path == "/":
            self._send(200, "text/html; charset=utf-8", state.render())
        elif self.path == "/api/state":
            body = json.dumps(state.snapshot, ensure_ascii=False)
            self._send(200, "application/json; charset=utf-8", body)
        else:
            self._send(404, "text/plain; charset=utf-8", "not found")

    def do_POST(self) -> None:
        """校验并保存新的增长参数。"""
        if self.path != "/api/config":
            self._send(404, "text/plain; charset=utf-8", "not found")
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
            config = Config.from_dict(json.loads(self.rfile.read(length)))
        except (KeyError, TypeError, ValueError) as error:
            body = json.dumps({"error": str(error)}, ensure_ascii=False)
            self._send(400, "application/json; charset=utf-8", body)
            return

        config.save()
        self.server.state.config = config
        self.server.controller.update(
            config.delta, config.ages, config.formation
        )
        self._send(200, "application/json; charset=utf-8", '{"ok": true}')

    def _send(self, code: int, content_type: str, body: str) -> None:
        """发送一个带 `Content-Length` 的完整响应。"""
        data = body.encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def main() -> int:
    """启动监视线程和 HTTP 服务，按 `Ctrl+C` 停止。

    Returns:
        进程退出码；正常停止时是 `0`。
    """
    stop = threading.Event()
    state = State(Config.load())
    config = state.config
    path = config_path()
    if not path.exists():
        try:
            config.save(path)
        except OSError as error:
            state.log(f"cannot save config: {error}")
    state.log(f"config: {path}")
    controller = Controller(state.log, config.delta, config.ages, config.formation)
    server = _Server(state, controller)
    thread = threading.Thread(
        target=watch,
        args=(controller, state, stop, server.shutdown),
        daemon=True,
    )
    thread.start()

    print(f"fm27 web: http://{HOST}:{PORT}")
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        stop.set()
        server.server_close()
        thread.join(timeout=5)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
