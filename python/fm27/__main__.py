"""`python -m fm27` 的入口：启动网页端。

和 `python -m fm27.web` 相同，返回值作为进程退出码。
"""

from .web import main

if __name__ == "__main__":
    raise SystemExit(main())
