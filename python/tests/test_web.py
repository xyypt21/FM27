import unittest

from fm27 import web
from fm27.model import Player, Status


def player(uid: int, age: int) -> Player:
    return Player(
        uid=uid,
        name=f"P{uid}",
        address=4096,
        kind=0,
        age=age,
        current_ability=100,
        potential_ability=120,
    )


class WebStateTests(unittest.TestCase):
    def test_publish_exposes_status_and_sorts_players(self) -> None:
        status = Status("2026-07-13", 1)

        web._publish(status, (player(2, 300), player(1, 200)))
        snapshot = web.state()

        self.assertEqual(snapshot["status"], {"game_date": "2026-07-13", "loads": 1})
        self.assertEqual([p["uid"] for p in snapshot["players"]], [1, 2])
        self.assertEqual(snapshot["players"][0]["age"], "20.0")

    def test_logs_keep_the_most_recent_lines(self) -> None:
        web._log("first")
        web._log("second")

        logs = web.state()["logs"]

        self.assertTrue(logs[-2].endswith("  first"))
        self.assertTrue(logs[-1].endswith("  second"))


if __name__ == "__main__":
    unittest.main()
