"""网页端的 HTML 模板。

`render` 把当前快照写进页面，打开页面就能看到最新状态；页面里的脚本仍会每
2 秒轮询 `/api/state` 继续更新。
"""

from __future__ import annotations

from html import escape
from string import Template

_TEMPLATE = Template("""<!doctype html>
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
  <div>Game date <strong id="date" class="value">$date</strong></div>
  <div>Loads <strong id="loads" class="value">$loads</strong></div>
</section>
<section>
  <h2>Log</h2>
  <pre id="log">$logs</pre>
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
""")


def render(status: dict[str, object] | None, logs: tuple[str, ...]) -> str:
    """把当前快照渲染成页面。

    Args:
        status: 当前状态快照；还没发布时为 `None`。
        logs: 最近的日志行。

    Returns:
        完整的 HTML 页面。
    """
    date = "unknown"
    loads = "unknown"
    if status is not None:
        if status.get("game_date"):
            date = escape(str(status["game_date"]))
        if status.get("loads") is not None:
            loads = escape(str(status["loads"]))
    return _TEMPLATE.substitute(
        date=date,
        loads=loads,
        logs=escape("\n".join(logs)),
    )
