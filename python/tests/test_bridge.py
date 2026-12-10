import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from fm27.bridge import Bridge, BridgeError, default_bridge_path
from fm27.model import Change


class RecordingInput(io.StringIO):
    """关闭后仍能检查已经写出的内容。"""

    def __init__(self) -> None:
        super().__init__()
        self.written = ""

    def write(self, text: str) -> int:
        self.written += text
        return super().write(text)


class FakeProcess:
    """只实现 Bridge 用到的管道和进程方法。"""

    def __init__(self, *responses: str) -> None:
        self.stdin = RecordingInput()
        self.stdout = io.StringIO("".join(response + "\n" for response in responses))
        self._returncode: int | None = None

    def poll(self) -> int | None:
        return self._returncode

    def wait(self, timeout: float | None = None) -> int:
        self._returncode = 0
        return 0

    def kill(self) -> None:
        self._returncode = -9


def bridge(*responses: str) -> Bridge:
    return Bridge(FakeProcess(*responses), Path("fm27-bridge.exe"))


class BridgeTests(unittest.TestCase):
    def test_sends_one_json_line_per_call(self) -> None:
        fake = FakeProcess('{"ok":true,"data":{"connected":false}}')
        client = Bridge(fake, Path("fm27-bridge.exe"))

        client.call("status")

        self.assertEqual(
            json.loads(fake.stdin.getvalue()),
            {"cmd": "status"},
        )

    def test_sends_fields(self) -> None:
        fake = FakeProcess('{"ok":true,"data":{"connected":true}}')
        client = Bridge(fake, Path("fm27-bridge.exe"))

        client.connect(writable=False)

        self.assertEqual(
            json.loads(fake.stdin.getvalue()),
            {"cmd": "connect", "writable": False},
        )

    def test_returns_data(self) -> None:
        client = bridge('{"ok":true,"data":{"connected":false}}')

        self.assertEqual(client.status().connected, False)

    def test_raises_on_error_response(self) -> None:
        client = bridge('{"ok":false,"error":"not connected"}')

        with self.assertRaisesRegex(BridgeError, "not connected"):
            client.call("players")

    def test_rejects_an_unexpected_response(self) -> None:
        client = bridge('{"data":null}')

        with self.assertRaises(BridgeError):
            client.call("status")

    def test_rejects_invalid_json(self) -> None:
        client = bridge("not json")

        with self.assertRaises(BridgeError):
            client.call("status")

    def test_rejects_a_closed_pipe(self) -> None:
        client = bridge()

        with self.assertRaises(BridgeError):
            client.call("status")

    def test_connect_defaults_to_read_only(self) -> None:
        client = bridge(
            '{"ok":true,"data":{"connected":true,"game_date":"2026-07-13","loads":3,"writable":false}}'
        )

        status = client.connect()

        self.assertTrue(status.connected)
        self.assertEqual(status.game_date, "2026-07-13")
        self.assertEqual(status.loads, 3)
        self.assertFalse(status.writable)

    def test_parses_players(self) -> None:
        client = bridge(
            '{"ok":true,"data":{"players":[{"uid":1,"name":"A B","address":4096,"kind":0,"age":245,"current_ability":100,"potential_ability":120}]}}'
        )

        players = client.players()

        self.assertEqual(len(players), 1)
        self.assertEqual(players[0].name, "A B")
        self.assertEqual(players[0].kind, 0)
        self.assertEqual(players[0].kind_text, "Player")
        self.assertEqual(players[0].age_text, "24.5")

    def test_writes_ca_changes(self) -> None:
        fake = FakeProcess(
            '{"ok":true,"data":{"written":[{"uid":1,"new_ca":102}],"failed":[{"uid":2,"reason":"changed"}]}}'
        )
        client = Bridge(fake, Path("fm27-bridge.exe"))
        changes = (
            Change(1, "A B", 4096, 0, 245, 100, 102, 120, 120),
            Change(2, "C D", 8192, 0, 200, 90, 92, 110, 110),
        )

        result = client.write_ca(changes)

        self.assertEqual(len(result.written), 1)
        self.assertEqual(result.written[0].new_ca, 102)
        self.assertEqual(len(result.failed), 1)
        self.assertEqual(result.failed[0].reason, "changed")
        self.assertEqual(
            json.loads(fake.stdin.getvalue()),
            {
                "cmd": "write_ca",
                "changes": [
                    {
                        "player": {
                            "uid": 1,
                            "name": "A B",
                            "address": 4096,
                            "kind": 0,
                            "age": 245,
                            "current_ability": 100,
                            "potential_ability": 120,
                        },
                        "new_ca": 102,
                    },
                    {
                        "player": {
                            "uid": 2,
                            "name": "C D",
                            "address": 8192,
                            "kind": 0,
                            "age": 200,
                            "current_ability": 90,
                            "potential_ability": 110,
                        },
                        "new_ca": 92,
                    },
                ],
            },
        )

    def test_close_is_idempotent(self) -> None:
        fake = FakeProcess()
        client = Bridge(fake, Path("fm27-bridge.exe"))

        client.close()
        client.close()

        self.assertEqual(json.loads(fake.stdin.written), {"cmd": "quit"})
        with self.assertRaisesRegex(BridgeError, "closed"):
            client.call("status")

    def test_bridge_path_prefers_the_program_directory(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            executable = Path(folder) / "fm27-bridge.exe"
            executable.touch()
            with patch("fm27.bridge.sys.argv", [str(Path(folder) / "fm27_preview.pyw")]):
                self.assertEqual(default_bridge_path(), executable)

    def test_bridge_path_falls_back_to_target_debug(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            with patch("fm27.bridge.sys.argv", [str(Path(folder) / "fm27_preview.pyw")]):
                self.assertEqual(
                    default_bridge_path(),
                    Path(__file__).resolve().parents[2]
                    / "target"
                    / "debug"
                    / "fm27-bridge.exe",
                )


if __name__ == "__main__":
    unittest.main()
