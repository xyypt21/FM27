import tempfile
import threading
import unittest
from pathlib import Path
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
        web._state.publish(Status("2026-07-13", 1))

        snapshot = web._state.snapshot

        self.assertEqual(
            snapshot["status"], {"game_date": "2026-07-13", "loads": 1}
        )

    def test_logs_keep_the_most_recent_lines(self) -> None:
        web._state.log("first")
        web._state.log("second")

        logs = web._state.snapshot["logs"]

        self.assertTrue(logs[-2].endswith("  first"))
        self.assertTrue(logs[-1].endswith("  second"))

    def test_watch_stops_the_server_on_error(self) -> None:
        stop = threading.Event()
        server = FakeServer()
        with tempfile.TemporaryDirectory() as directory:
            config_file = Path(directory) / "fm27.json"
            with (
                patch("fm27.web.Controller") as controller,
                patch("fm27.web.config_path", return_value=config_file),
            ):
                controller.return_value.tick.side_effect = RuntimeError("gone")
                web._Server.watch(server, stop)

            self.assertTrue(config_file.exists())

        self.assertTrue(stop.is_set())
        self.assertTrue(server.shutdown_called)
        self.assertTrue(
            web._state.snapshot["logs"][-1].endswith("  watch error: gone")
        )


if __name__ == "__main__":
    unittest.main()
