"""启动 FM27 CA 增长窗口。"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from fm27.growth_gui import main  # noqa: E402

main()
