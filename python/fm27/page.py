"""网页端的页面和 HTTP 基类。

`PAGE` 是内嵌页面，`QuietHandler` 显式关掉标准库默认的每请求访问日志，避免
页面每 2 秒轮询时刷屏。
"""

from __future__ import annotations

from http.server import BaseHTTPRequestHandler


class QuietHandler(BaseHTTPRequestHandler):
    """关闭默认的每请求访问日志，避免轮询刷屏。"""

    def log_message(self, format: str, *args: object) -> None:
        """忽略请求日志。"""
        del format, args


PAGE = """<!doctype html>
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
