"""`python -m fm27` 的入口。

把参数原样交给 `cli.main`，返回值作为进程退出码。不带子命令时由 `cli` 打印
帮助并返回 `0`。
"""

from .cli import main

if __name__ == "__main__":
    raise SystemExit(main())
