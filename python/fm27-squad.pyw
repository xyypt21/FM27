"""启动 FM27 阵容深度窗口。"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from fm27.squad_gui import main  # noqa: E402

main()
