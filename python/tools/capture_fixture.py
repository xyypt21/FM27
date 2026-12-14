r"""从正在运行的游戏抓一份匿名球员快照，供 Rust 对拍使用。

脚本连接当前的 `fm27-bridge.exe`，读取存档日期和一线队球员，然后把 UID、
姓名和内存地址替换成按顺序生成的稳定值，只保留规则会用到的年龄、CA、PA、
位置和租借方向。这样 fixture 不包含真实球员信息，但仍保留真实的数据分布。

运行前需要先构建桥并加载存档：

```text
cd rust
cargo build
cd ..\python
python tools/capture_fixture.py
```

输出写到 `rust/crates/fm27-core/tests/fixtures/roster.json`，再运行
`python tools/make_golden.py` 把它加入 golden fixture。
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from fm27.client import Bridge  # noqa: E402
from fm27.monitor import is_loaded  # noqa: E402

OUTPUT = (
    Path(__file__).resolve().parents[2]
    / "rust"
    / "crates"
    / "fm27-core"
    / "tests"
    / "fixtures"
    / "roster.json"
)


def main() -> None:
    bridge = Bridge.start()
    status = bridge.status()
    if not is_loaded(status):
        raise SystemExit("the game is not loaded")
    players = bridge.players()

    rows = []
    for index, player in enumerate(players, start=1):
        rows.append(
            {
                "uid": index,
                "name": f"Player {index:02}",
                "address": index * 4096,
                "kind": player.kind,
                "age": player.age,
                "current_ability": player.current_ability,
                "potential_ability": player.potential_ability,
                "positions": list(player.positions),
                "loan": player.loan,
            }
        )

    data = {
        "source": {
            "game_date": status.game_date,
            "loads": status.loads,
        },
        "players": rows,
    }
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUTPUT} ({len(rows)} players)")


if __name__ == "__main__":
    main()
