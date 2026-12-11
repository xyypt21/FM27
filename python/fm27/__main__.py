"""命令行入口；不带子命令时启动图形界面。"""

from .cli import main

if __name__ == "__main__":
    raise SystemExit(main())
