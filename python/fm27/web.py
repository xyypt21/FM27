"""本地网页端：只读状态和日志，后台自动监视月份。

一个进程同时做两件事：后台线程按 `Controller` 的轮询间隔检查月份并写入，
HTTP 服务把一个内嵌页面和当前快照发给浏览器。页面每 2 秒轮询一次，不做
SSE 或 WebSocket。

启动：

```text
python -m fm27.web
```

默认只监听 `127.0.0.1:8765`，不对外网开放。端口不允许复用，第二个实例会直接
绑定失败。写入规则、月份状态机仍由 `controller.py` 负责，这里只发布快照。
"""

from __future__ import annotations

import json
import threading
import time
from collections import deque
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from .bridge import BridgeError
from .controller import POLL_INTERVAL_MS, Controller
from .model import Status

HOST = "127.0.0.1"
PORT = 8765

# 页面只展示最近这些行日志。
LOG_LIMIT = 200

# 后台线程写、HTTP 线程读；所有读写都持这把锁。
_lock = threading.Lock()
_state: dict[str, object] = {
    "status": None,
    "logs": deque(maxlen=LOG_LIMIT),
}


def _log(message: str) -> None:
    """带 `HH:MM:SS` 前缀把一条日志放进快照。"""
    line = f"{time.strftime('%H:%M:%S')}  {message}"
    with _lock:
        logs = _state["logs"]
        assert isinstance(logs, deque)
        logs.append(line)


def _publish(status: Status) -> None:
    """用本轮状态替换快照。"""
    with _lock:
        _state["status"] = {
            "game_date": status.game_date,
            "loads": status.loads,
        }


def state() -> dict[str, object]:
    """返回当前快照，供 HTTP 响应序列化。"""
    with _lock:
        logs = _state["logs"]
        assert isinstance(logs, deque)
        return {
            "status": _state["status"],
            "logs": list(logs),
        }


def _watch(stop: threading.Event, server: _Server) -> None:
    """后台监视循环；出错时记录日志并停止 HTTP 服务。"""
    controller = Controller(_log)
    try:
        while not stop.is_set():
            status = controller.tick()
            if status is not None:
                _publish(status)
            stop.wait(POLL_INTERVAL_MS / 1000)
    except (
        BridgeError,
        OSError,
        ValueError,
        KeyError,
        TypeError,
        RuntimeError,
    ) as error:
        _log(f"watch error: {error}")
        stop.set()
        server.shutdown()


class _Server(ThreadingHTTPServer):
    """禁止端口复用，第二个实例必须绑定失败，不能和第一个抢请求。"""

    allow_reuse_address = False


class _Handler(BaseHTTPRequestHandler):
    """只处理页面和快照两个 GET 路径。"""

    def do_GET(self) -> None:
        """返回内嵌页面或当前快照。"""
        if self.path == "/":
            self._send(200, "text/html; charset=utf-8", _PAGE.encode("utf-8"))
        elif self.path == "/api/state":
            body = json.dumps(state(), ensure_ascii=False)
            self._send(200, "application/json; charset=utf-8", body.encode("utf-8"))
        else:
            self._send(404, "text/plain; charset=utf-8", b"not found")

    def log_message(self, format: str, *args: object) -> None:
        """不打印每个请求，避免轮询刷屏。"""
        del format, args

    def _send(self, code: int, content_type: str, body: bytes) -> None:
        """发送一个带 `Content-Length` 的完整响应。"""
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def main() -> int:
    """启动监视线程和 HTTP 服务，按 `Ctrl+C` 停止。

    Returns:
        进程退出码；正常停止时是 `0`。
    """
    stop = threading.Event()
    server = _Server((HOST, PORT), _Handler)
    thread = threading.Thread(target=_watch, args=(stop, server), daemon=True)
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


_PAGE = """<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>FM27</title>
<style>
  body { font: 14px/1.5 system-ui, sans-serif; margin: 24px; color: #222; }
  h1 { font-size: 20px; margin: 0 0 16px; }
  h2 { font-size: 15px; margin: 0 0 8px; }
  section { margin-bottom: 24px; }
  #log { background: #f6f6f6; padding: 8px; height: 180px; overflow: auto; margin: 0; }
  .value { font-variant-numeric: tabular-nums; }
</style>
<h1>FM27</h1>
<section>
  <h2>Status</h2>
  <div>Game date <strong id="date" class="value">unknown</strong></div>
  <div>Loads <strong id="loads" class="value">unknown</strong></div>
</section>
<section>
  <h2>Log</h2>
  <pre id="log"></pre>
</section>
<script>
async function poll() {
  try {
    const response = await fetch("/api/state");
    const state = await response.json();
    const status = state.status || {};
    document.querySelector("#date").textContent = status.game_date || "unknown";
    document.querySelector("#loads").textContent =
      status.loads === null || status.loads === undefined ? "unknown" : status.loads;
    const log = document.querySelector("#log");
    log.textContent = state.logs.join("\\n");
    log.scrollTop = log.scrollHeight;
  } catch (error) {
    document.querySelector("#date").textContent = "disconnected";
  }
  setTimeout(poll, 2000);
}

poll();
</script>
</html>
"""


if __name__ == "__main__":
    raise SystemExit(main())
