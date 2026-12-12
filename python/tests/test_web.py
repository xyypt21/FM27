import unittest

from fm27 import web
from fm27.model import Status


class WebStateTests(unittest.TestCase):
    def test_publish_exposes_status(self) -> None:
        web._publish(Status("2026-07-13", 1))

        snapshot = web.state()

        self.assertEqual(
            snapshot["status"], {"game_date": "2026-07-13", "loads": 1}
        )

    def test_logs_keep_the_most_recent_lines(self) -> None:
        web._log("first")
        web._log("second")

        logs = web.state()["logs"]

        self.assertTrue(logs[-2].endswith("  first"))
        self.assertTrue(logs[-1].endswith("  second"))


if __name__ == "__main__":
    unittest.main()
