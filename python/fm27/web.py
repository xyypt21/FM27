"""本地网页端：只读状态和日志，后台自动监视月份。

一个进程同时做两件事：后台线程按 `Controller` 的轮询间隔检查月份并写入，
HTTP 服务把 `page.html` 和当前快照发给浏览器。页面每 2 秒轮询一次，不做
SSE 或 WebSocket。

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
import time
from html import escape
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from string import Template

from .boost import AbilityAges
from .config import Config, config_path
from .controller import POLL_INTERVAL_MS, Controller
from .model import Status

HOST = "127.0.0.1"
PORT = 8765

# 页面只展示最近这些行日志。
LOG_LIMIT = 200

_PAGE = Template(Path(__file__).with_name("page.html").read_text(encoding="utf-8"))


class _State:
    """页面读到的快照和当前增长参数。

    快照只有后台线程更新：每次都整块替换 `snapshot`，HTTP 线程只读引用，
    所以不需要锁。日志也只保存在快照里，不再单独维护一份。
    """

    def __init__(self, config: Config) -> None:
        self.config = config
        self.snapshot: dict[str, object] = {"status": None, "logs": ()}

    def set_config(self, config: Config) -> None:
        """更新页面显示的配置。"""
        self.config = config

    def log(self, message: str) -> None:
        """打印带时间前缀的一行，并放进快照。"""
        line = f"{time.strftime('%H:%M:%S')}  {message}"
        print(line, flush=True)
        logs = self.snapshot["logs"]
        self.snapshot = {
            **self.snapshot,
            "logs": (*logs, line)[-LOG_LIMIT:],
        }

    def publish(self, status: Status) -> None:
        """用本轮状态替换快照。"""
        self.snapshot = {
            "status": {"game_date": status.game_date, "loads": status.loads},
            "logs": self.snapshot["logs"],
        }

    def render(self) -> str:
        """把当前快照和配置渲染成页面。"""
        snapshot = self.snapshot
        status = snapshot["status"] or {}
        date = status.get("game_date") or "unknown"
        loads = status.get("loads")
        config = self.config
        ages = config.ages
        return _PAGE.substitute(
            date=escape(str(date)),
            loads=escape("unknown" if loads is None else str(loads)),
            logs=escape("\n".join(snapshot["logs"])),
            delta=config.delta,
            seventy_age=ages.seventy_age,
            eighty_age=ages.eighty_age,
            ninety_age=ages.ninety_age,
            growth_age=ages.growth_age,
        )


_state = _State(Config.load())


class _Server(ThreadingHTTPServer):
    """禁止端口复用，第二个实例必须绑定失败，不能和第一个抢请求。"""

    allow_reuse_address = False
    controller: Controller | None = None

    def watch(self, stop: threading.Event) -> None:
        """后台监视循环；出错时记录日志并停止 HTTP 服务。"""
        config = _state.config
        path = config_path()
        if not path.exists():
            try:
                config.save(path)
            except OSError as error:
                _state.log(f"cannot save config: {error}")
        _state.log(f"config: {path}")
        controller = Controller(_state.log, config.delta, config.ages)
        self.controller = controller
        try:
            while not stop.is_set():
                _state.publish(controller.tick())
                stop.wait(POLL_INTERVAL_MS / 1000)
        except Exception as error:  # noqa: BLE001 - 后台线程出错只记录并停止
            _state.log(f"watch error: {error}")
            stop.set()
            self.shutdown()


class _QuietHandler(BaseHTTPRequestHandler):
    """关闭默认的每请求访问日志，避免轮询刷屏。"""

    def log_message(self, format: str, *args: object) -> None:
        """忽略请求日志。"""
        del format, args


class _Handler(_QuietHandler):
    """处理页面、快照和配置更新。"""

    def do_GET(self) -> None:
        """返回页面或当前快照。"""
        if self.path == "/":
            self._send(200, "text/html; charset=utf-8", _state.render())
        elif self.path == "/api/state":
            body = json.dumps(_state.snapshot, ensure_ascii=False)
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
            data = json.loads(self.rfile.read(length))
            config = Config(
                delta=int(data["delta"]),
                ages=AbilityAges(
                    growth_age=int(data["growth_age"]),
                    ninety_age=int(data["ninety_age"]),
                    eighty_age=int(data["eighty_age"]),
                    seventy_age=int(data["seventy_age"]),
                ),
            )
        except (KeyError, TypeError, ValueError) as error:
            body = json.dumps({"error": str(error)}, ensure_ascii=False)
            self._send(400, "application/json; charset=utf-8", body)
            return

        config.save()
        _state.set_config(config)
        controller = getattr(self.server, "controller", None)
        if controller is not None:
            controller.update(config.delta, config.ages)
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
    server = _Server((HOST, PORT), _Handler)
    thread = threading.Thread(target=server.watch, args=(stop,), daemon=True)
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
