import threading
import unittest
from unittest.mock import patch

from fm27 import web
from fm27.model import Status


class FakeServer:
    def __init__(self) -> None:
        self.shutdown_called = False

    def shutdown(self) -> None:
        self.shutdown_called = True


class WebStateTests(unittest.TestCase):
    def test_publish_exposes_status(self) -> None:
        web._publish(Status("2026-07-13", 1))

        snapshot = web._snapshot

        self.assertEqual(
            snapshot["status"], {"game_date": "2026-07-13", "loads": 1}
        )

    def test_logs_keep_the_most_recent_lines(self) -> None:
        web._log("first")
        web._log("second")

        logs = web._snapshot["logs"]

        self.assertTrue(logs[-2].endswith("  first"))
        self.assertTrue(logs[-1].endswith("  second"))

    def test_watch_stops_the_server_on_error(self) -> None:
        stop = threading.Event()
        server = FakeServer()
        with patch("fm27.web.Controller") as controller:
            controller.return_value.tick.side_effect = RuntimeError("gone")
            web._watch(stop, server)

        self.assertTrue(stop.is_set())
        self.assertTrue(server.shutdown_called)
        self.assertTrue(web._snapshot["logs"][-1].endswith("  watch error: gone"))


if __name__ == "__main__":
    unittest.main()
