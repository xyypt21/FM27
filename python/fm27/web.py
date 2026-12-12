"""本地网页端：只读状态、球员和日志，后台自动监视月份。

一个进程同时做两件事：后台线程按 `Controller` 的轮询间隔检查月份并写入，
HTTP 服务把一个内嵌页面和当前快照发给浏览器。页面每 2 秒轮询一次，不做
SSE 或 WebSocket。

启动：

```text
python -m fm27.web
```

默认只监听 `127.0.0.1:8765`，不对外网开放。写入规则、月份状态机仍由
`controller.py` 负责，这里只发布快照。
"""

from __future__ import annotations

import json
import threading
import time
from collections import deque
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from .controller import POLL_INTERVAL_MS, Controller
from .model import Player, Status

HOST = "127.0.0.1"
PORT = 8765

# 页面只展示最近这些行日志。
LOG_LIMIT = 200

# 后台线程写、HTTP 线程读；所有读写都持这把锁。
_lock = threading.Lock()
_state: dict[str, object] = {
    "status": None,
    "players": [],
    "logs": deque(maxlen=LOG_LIMIT),
}


def _log(message: str) -> None:
    """带 `HH:MM:SS` 前缀把一条日志放进快照。"""
    line = f"{time.strftime('%H:%M:%S')}  {message}"
    with _lock:
        logs = _state["logs"]
        assert isinstance(logs, deque)
        logs.append(line)


def _player_json(player: Player) -> dict[str, object]:
    """把一个球员转成页面需要的字段。"""
    return {
        "uid": player.uid,
        "name": player.name,
        "age": player.age_text,
        "ca": player.current_ability,
        "pa": player.potential_ability,
    }


def _publish(status: Status, players: tuple[Player, ...]) -> None:
    """用本轮状态和球员替换快照，球员按年龄、姓名和 UID 排序。"""
    ordered = sorted(players, key=lambda p: (p.age, p.name.casefold(), p.uid))
    with _lock:
        _state["status"] = {
            "game_date": status.game_date,
            "loads": status.loads,
        }
        _state["players"] = [_player_json(player) for player in ordered]


def state() -> dict[str, object]:
    """返回当前快照，供 HTTP 响应序列化。"""
    with _lock:
        logs = _state["logs"]
        assert isinstance(logs, deque)
        return {
            "status": _state["status"],
            "players": list(_state["players"]),
            "logs": list(logs),
        }


def _watch(stop: threading.Event) -> None:
    """后台监视循环；`stop` 置位后关闭桥并退出。"""
    controller = Controller(_log)
    try:
        while not stop.is_set():
            status = controller.tick()
            if status is not None:
                _publish(status, controller.players)
            stop.wait(POLL_INTERVAL_MS / 1000)
    finally:
        controller.close()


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
    thread = threading.Thread(target=_watch, args=(stop,), daemon=True)
    thread.start()

    server = ThreadingHTTPServer((HOST, PORT), _Handler)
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
  table { border-collapse: collapse; width: 100%; }
  th, td { text-align: left; padding: 4px 8px; border-bottom: 1px solid #ddd; }
  th:nth-child(n+3), td:nth-child(n+3) { text-align: right; }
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
  <h2>Players (<span id="count">0</span>)</h2>
  <table>
    <thead><tr><th>UID</th><th>Name</th><th>Age</th><th>CA</th><th>PA</th></tr></thead>
    <tbody id="players"></tbody>
  </table>
</section>
<section>
  <h2>Log</h2>
  <pre id="log"></pre>
</section>
<script>
function esc(text) {
  const div = document.createElement("div");
  div.textContent = text;
  return div.innerHTML;
}

async function poll() {
  try {
    const response = await fetch("/api/state");
    const state = await response.json();
    const status = state.status || {};
    document.querySelector("#date").textContent = status.game_date || "unknown";
    document.querySelector("#loads").textContent =
      status.loads === null || status.loads === undefined ? "unknown" : status.loads;
    document.querySelector("#count").textContent = state.players.length;
    document.querySelector("#players").innerHTML = state.players.map((p) =>
      `<tr><td>${p.uid}</td><td>${esc(p.name)}</td>` +
      `<td>${p.age}</td><td>${p.ca}</td><td>${p.pa}</td></tr>`
    ).join("");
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
