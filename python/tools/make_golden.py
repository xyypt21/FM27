"""生成 Rust 规则层对拍用的 golden fixture。

脚本用 Python 的现有实现跑一批固定输入，把 `rate`、`plan`、`build`、`buy`、
`sell` 和页面快照的结果写成 JSON。Rust 测试读取同一份文件，逐字段比较，确保
`rust/crates/fm27-core`、`rust/crates/fm27-app` 和 `python/fm27` 的规则一致。

在仓库根目录运行：

```text
python python/tools/make_golden.py
```

输出固定写到 `rust/crates/fm27-core/tests/fixtures/golden.json`，内容只依赖
输入，可重复生成。
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

from fm27.bridge_session import Report  # noqa: E402
from fm27.config import Config  # noqa: E402
from fm27.growth import plan, rate  # noqa: E402
from fm27.lineup import build, buy, sell  # noqa: E402
from fm27.page import State  # noqa: E402
from fm27.records import Player, Status  # noqa: E402

FIXTURES = (
    Path(__file__).resolve().parents[2]
    / "rust"
    / "crates"
    / "fm27-core"
    / "tests"
    / "fixtures"
)
OUTPUT = FIXTURES / "golden.json"
ROSTER = FIXTURES / "roster.json"


def player(
    uid: int,
    name: str,
    age: int,
    ca: int,
    pa: int,
    positions: tuple[str, ...],
    loan: str | None = None,
) -> Player:
    """构造一名读取层会给出的球员。"""
    return Player(
        uid=uid,
        name=name,
        address=uid * 4096,
        kind=0,
        age=age,
        current_ability=ca,
        potential_ability=pa,
        positions=positions,
        loan=loan,
    )


def describe(player: Player) -> dict[str, object]:
    """把球员转成 fixture 里的 JSON，包含增长结果。"""
    return {
        "uid": player.uid,
        "name": player.name,
        "address": player.address,
        "kind": player.kind,
        "age": player.age,
        "current_ability": player.current_ability,
        "potential_ability": player.potential_ability,
        "positions": list(player.positions),
        "loan": player.loan,
        "ceiling": player.ceiling,
        "expected_pa": player.expected_pa,
        "expected_ca": player.expected_ca,
    }


def lineup_rows(rows: tuple) -> list[dict[str, object]]:
    """把阵容行转成 fixture 里的 JSON。"""
    return [
        {
            "position": row.position,
            "slot": row.slot,
            "uid": row.uid,
            "name": row.name,
            "age": row.age,
            "expected_ca": row.expected_ca,
            "expected_pa": row.expected_pa,
        }
        for row in rows
    ]


def scenario(
    name: str,
    config: Config,
    players: tuple[Player, ...],
) -> dict[str, object]:
    """跑一遍全部规则，返回输入和期望输出。"""
    rated = rate(players, config.delta, config.ages)
    changes = plan(rated, config.delta)
    rows = build(rated, config.formation)
    threshold, buys = buy(rows)
    sells = sell(rated, rows, config.ages, threshold)
    status = Status("2026-07-06", 1)
    state = State(config)
    state.publish(
        Report(
            status=status,
            changes=changes,
            lines=rows,
            buy_threshold=threshold,
            buys=buys,
            sells=sells,
            player_count=len(rated),
        )
    )
    return {
        "name": name,
        "config": config.to_dict(),
        "players": [describe(player) for player in rated],
        "plan": [
            {"uid": change.uid, "new_ca": change.new_ca}
            for change in changes
        ],
        "lineup": lineup_rows(rows),
        "buy": {
            "threshold": threshold,
            "rows": [
                {"position": row.position, "score": row.score}
                for row in buys
            ],
        },
        "sell": [
            {
                "name": row.name,
                "age": row.age,
                "positions": list(row.positions),
                "expected_ca": row.expected_ca,
                "expected_pa": row.expected_pa,
            }
            for row in sells
        ],
        "snapshot": json.loads(json.dumps(state.snapshot, ensure_ascii=False)),
    }


def default_players() -> tuple[Player, ...]:
    """覆盖年龄档、租借、并列排序和外卡。"""
    return (
        player(1, "Young Striker", 179, 80, 180, ("st",)),
        player(2, "Bench Back", 180, 100, 160, ("dc", "dm")),
        player(3, "Ace Center", 199, 120, 170, ("dc", "mc")),
        player(4, "Loan In", 200, 110, 150, ("dc",), loan="in"),
        player(5, "Wide Mid", 219, 130, 160, ("mc", "aml")),
        player(6, "Old Mid", 220, 140, 150, ("mc",)),
        player(7, "Keeper One", 239, 150, 160, ("gk",)),
        player(8, "Keeper Two", 240, 160, 200, ("gk",)),
        player(9, "Loan Out", 210, 90, 200, ("dc",), loan="out"),
        player(10, "Twin A", 200, 110, 140, ("mc",)),
        player(11, "Twin B", 200, 110, 140, ("mc",)),
        player(12, "High PA", 200, 100, 200, ("st",)),
        player(13, "Low PA", 200, 150, 160, ("st",)),
        player(14, "Wing Back", 210, 105, 155, ("wbl", "wbr")),
        player(15, "Attacking Mid", 205, 125, 145, ("amc", "amr")),
        player(16, "Defensive Mid", 215, 115, 135, ("dm",)),
    )


def custom_players() -> tuple[Player, ...]:
    """用非默认年龄和 delta 覆盖同一批分支。"""
    return (
        player(1, "Sweeper", 169, 70, 190, ("sw",)),
        player(2, "Left Back", 170, 95, 150, ("dl",)),
        player(3, "Center Back", 189, 120, 160, ("dc",)),
        player(4, "Right Back", 190, 130, 170, ("dr",)),
        player(5, "Holding Mid", 200, 140, 180, ("dm", "mc")),
        player(6, "Central Mid", 210, 150, 190, ("mc",)),
        player(7, "Left Wing", 219, 160, 200, ("aml",)),
        player(8, "Right Wing", 220, 170, 210, ("amr",)),
        player(9, "Target", 230, 180, 220, ("st",)),
        player(10, "Backup Keeper", 199, 100, 140, ("gk",)),
    )


def roster_players() -> tuple[Player, ...] | None:
    """读取 `capture_fixture.py` 抓到的匿名快照；文件不存在时返回 `None`。"""
    if not ROSTER.is_file():
        return None
    raw = json.loads(ROSTER.read_text(encoding="utf-8"))
    return tuple(
        Player(
            uid=item["uid"],
            name=item["name"],
            address=item["address"],
            kind=item["kind"],
            age=item["age"],
            current_ability=item["current_ability"],
            potential_ability=item["potential_ability"],
            positions=tuple(item["positions"]),
            loan=item.get("loan"),
        )
        for item in raw["players"]
    )


def main() -> None:
    # 年龄都是十分之一年：179 是 17.9 岁，180 是 18.0 岁，以此类推。
    default = Config(1, (24, 22, 20, 18))
    custom = Config(
        3,
        (23, 21, 19, 17),
        (
            ("gk", 1),
            ("sw", 0),
            ("dl", 1),
            ("dc", 2),
            ("dr", 1),
            ("dm", 1),
            ("ml", 0),
            ("mc", 2),
            ("mr", 0),
            ("aml", 1),
            ("amc", 0),
            ("amr", 1),
            ("st", 1),
            ("wbl", 0),
            ("wbr", 0),
        ),
    )
    scenarios = [
        scenario("default", default, default_players()),
        scenario("custom", custom, custom_players()),
    ]
    roster = roster_players()
    if roster is not None:
        scenarios.append(scenario("roster", default, roster))
    data = {
        "source": "python/fm27",
        "scenarios": scenarios,
    }
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUTPUT}")


if __name__ == "__main__":
    main()
