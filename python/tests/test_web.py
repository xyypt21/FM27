import threading
import unittest

from fm27 import page, web
from fm27.bridge_session import Report
from fm27.config import DEFAULT_AGES, POSITIONS, Config
from fm27.lineup import LineupRow, SellRow, buy
from fm27.records import CaChange, Status


def report(
    status: Status,
    changes: tuple[CaChange, ...] = (),
    lines: tuple[LineupRow, ...] = (),
    sells: tuple[SellRow, ...] = (),
) -> Report:
    threshold, buys = buy(lines)
    return Report(status, changes, lines, threshold, buys, sells, 0)


class FakeController:
    def tick(self) -> Status:
        raise RuntimeError("gone")


class WebStateTests(unittest.TestCase):
    def setUp(self) -> None:
        self.state = page.State(Config(1, DEFAULT_AGES))

    def test_render_has_a_field_for_every_position(self) -> None:
        html = self.state.render()

        for position in POSITIONS:
            self.assertIn(f'name="{position}"', html)

    def test_render_puts_buy_between_status_and_preview(self) -> None:
        html = self.state.render()

        self.assertLess(
            html.index("<h2>Status</h2>"),
            html.index("<h2>Buy</h2>"),
        )
        self.assertLess(
            html.index("<h2>Buy</h2>"),
            html.index("<h2>Preview</h2>"),
        )

    def test_render_puts_sell_after_buy(self) -> None:
        html = self.state.render()

        self.assertLess(
            html.index("<h2>Buy</h2>"),
            html.index("<h2>Sell</h2>"),
        )
        self.assertLess(
            html.index("<h2>Sell</h2>"),
            html.index("<h2>Preview</h2>"),
        )

    def test_render_puts_settings_last(self) -> None:
        html = self.state.render()

        self.assertGreater(
            html.index("<h2>Settings</h2>"),
            html.index("<h2>Log</h2>"),
        )

    def test_publish_exposes_buy_ranking(self) -> None:
        rows = tuple(
            LineupRow(
                position=position,
                slot=1,
                name=position,
                age="20.0",
                expected_ca=200,
                expected_pa=epa,
            )
            for position, epa in (
                ("dc", 100),
                ("st", 101),
                ("gk", 102),
                ("mc", 103),
                ("aml", 104),
            )
        )

        self.state.publish(report(Status("2026-07-13", 1), (), rows))

        self.assertEqual(self.state.snapshot["buy_threshold"], 101)
        self.assertEqual(
            self.state.snapshot["buy"],
            [
                {"position": "dc", "score": 1},
            ],
        )

    def test_publish_exposes_sell_candidates(self) -> None:
        sells = (
            SellRow(
                name="A B",
                age="24.0",
                positions=("dc",),
                expected_ca=100,
                expected_pa=120,
            ),
        )

        self.state.publish(report(Status("2026-07-13", 1), (), (), sells))

        self.assertEqual(
            self.state.snapshot["sell"],
            [
                {
                    "name": "A B",
                    "age": "24.0",
                    "positions": ("dc",),
                    "expected_ca": 100,
                    "expected_pa": 120,
                },
            ],
        )

    def test_publish_exposes_status(self) -> None:
        self.state.publish(report(Status("2026-07-13", 1), ()))

        snapshot = self.state.snapshot

        self.assertEqual(
            snapshot["status"], {"game_date": "2026-07-13", "loads": 1}
        )

    def test_publish_exposes_the_lineup(self) -> None:
        rows = (
            LineupRow(
                position="dc",
                slot=1,
                name="A B",
                age="20.0",
                expected_ca=122,
                expected_pa=180,
            ),
        )

        self.state.publish(report(Status("2026-07-13", 1), (), rows))

        self.assertEqual(
            self.state.snapshot["lineup"],
            [
                {
                    "position": "dc",
                    "slot": 1,
                    "name": "A B",
                    "age": "20.0",
                    "expected_ca": 122,
                    "expected_pa": 180,
                },
            ],
        )

    def test_publish_sorts_preview_by_age(self) -> None:
        older = CaChange(
            uid=1,
            name="Older",
            address=4096,
            kind=0,
            age=240,
            current_ability=100,
            potential_ability=120,
            positions=("st",),
            new_ca=101,
            ceiling=120,
            expected_pa=120,
            expected_ca=100,
        )
        younger = CaChange(
            uid=2,
            name="Younger",
            address=4097,
            kind=0,
            age=180,
            current_ability=100,
            potential_ability=120,
            positions=("dc",),
            new_ca=101,
            ceiling=120,
            expected_pa=120,
            expected_ca=112,
        )

        self.state.publish(report(Status("2026-07-13", 1), (older, younger)))

        preview = self.state.snapshot["preview"]
        self.assertEqual([row["age"] for row in preview], ["18.0", "24.0"])
        self.assertEqual(
            preview[0],
            {
                "name": "Younger",
                "age": "18.0",
                "positions": ("dc",),
                "current_ability": 100,
                "new_ca": 101,
                "ceiling": 120,
                "expected_pa": 120,
                "expected_ca": 112,
                "potential_ability": 120,
            },
        )

    def test_logs_keep_the_most_recent_lines(self) -> None:
        self.state.log("first")
        self.state.log("second")

        logs = self.state.snapshot["logs"]

        self.assertTrue(logs[-2].endswith("  first"))
        self.assertTrue(logs[-1].endswith("  second"))

    def test_watch_stops_the_server_on_error(self) -> None:
        stop = threading.Event()
        shutdown_called = []

        web.watch(
            FakeController(), self.state, stop, lambda: shutdown_called.append(True)
        )

        self.assertTrue(stop.is_set())
        self.assertEqual(shutdown_called, [True])
        self.assertTrue(
            self.state.snapshot["logs"][-1].endswith("  watch error: gone")
        )


if __name__ == "__main__":
    unittest.main()
