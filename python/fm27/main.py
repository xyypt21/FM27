"""启动网页端并打开浏览器。

在 `python/` 目录运行：

```text
python -m fm27.main
```

打包后的 `fm27.exe` 双击也会走这里。后台自动监视月份，默认浏览器打开
`http://127.0.0.1:8765`。按 `Ctrl+C` 或关闭控制台窗口停止。网页只绑定本机，
不对外网开放。
"""

from __future__ import annotations

import threading
import webbrowser

from fm27.web import HOST, PORT, main

URL = f"http://{HOST}:{PORT}"


if __name__ == "__main__":
    timer = threading.Timer(1.0, webbrowser.open, args=(URL,))
    timer.daemon = True
    timer.start()
    try:
        raise SystemExit(main())
    except OSError as error:
        print(f"cannot start the server: {error}")
        print(f"if it is already running, open {URL}")
        input("Press Enter to close...")
