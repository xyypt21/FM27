import io
import unittest
from contextlib import redirect_stderr, redirect_stdout
from unittest.mock import patch

from fm27 import cli
from fm27.boost import DEFAULT_AGES
from fm27.bridge import BridgeError
from fm27.model import CaChange, Player, Status


def player() -> Player:
    return Player(
        uid=1,
        name="A B",
        address=4096,
        kind=0,
        age=230,
        current_ability=100,
        potential_ability=120,
    )


class FakeBridge:
    def __init__(self) -> None:
        self.status_value = Status("2026-07-13", 1)
        self.player_values = (player(),)
        self.closed = False

    def status(self) -> Status:
        return self.status_value

    def players(self) -> tuple[Player, ...]:
        return self.player_values

    def close(self) -> None:
        self.closed = True


class SettingsTests(unittest.TestCase):
    def test_defaults_match_the_growth_rules(self) -> None:
        args = cli.build_parser().parse_args(["preview"])

        self.assertEqual(cli.settings_from(args), (1, DEFAULT_AGES))

    def test_reads_every_growth_option(self) -> None:
        args = cli.build_parser().parse_args(
            [
                "watch",
                "--delta",
                "2",
                "--growth-age",
                "23",
                "--ninety-age",
                "21",
                "--eighty-age",
                "19",
                "--seventy-age",
                "17",
            ]
        )

        delta, ages = cli.settings_from(args)

        self.assertEqual(delta, 2)
        self.assertEqual(
            ages,
            cli.AbilityAges(
                growth_age=23,
                ninety_age=21,
                eighty_age=19,
                seventy_age=17,
            ),
        )

    def test_rejects_invalid_settings(self) -> None:
        args = cli.build_parser().parse_args(["preview", "--delta", "0"])

        with self.assertRaisesRegex(ValueError, "outside"):
            cli.settings_from(args)


class CommandTests(unittest.TestCase):
    def run_main(self, argv: list[str], bridge: FakeBridge) -> tuple[int, str, str]:
        out = io.StringIO()
        err = io.StringIO()
        with (
            patch("fm27.cli.Bridge.start", return_value=bridge),
            redirect_stdout(out),
            redirect_stderr(err),
        ):
            code = cli.main(argv)
        return code, out.getvalue(), err.getvalue()

    def test_status_prints_the_date_and_closes_the_bridge(self) -> None:
        bridge = FakeBridge()

        code, out, _ = self.run_main(["status"], bridge)

        self.assertEqual(code, 0)
        self.assertIn("2026-07-13", out)
        self.assertIn("Loads      1", out)
        self.assertTrue(bridge.closed)

    def test_players_prints_the_table(self) -> None:
        bridge = FakeBridge()

        code, out, _ = self.run_main(["players"], bridge)

        self.assertEqual(code, 0)
        self.assertIn("UID", out)
        self.assertIn("A B", out)
        self.assertIn("23.0", out)
        self.assertTrue(bridge.closed)

    def test_preview_does_not_write(self) -> None:
        bridge = FakeBridge()

        code, out, _ = self.run_main(["preview"], bridge)

        self.assertEqual(code, 0)
        self.assertIn("CA limit", out)
        self.assertIn("101", out)
        self.assertIn("1 player; 1 would gain CA", out)
        self.assertTrue(bridge.closed)

    def test_reports_a_bridge_error(self) -> None:
        out = io.StringIO()
        err = io.StringIO()
        with (
            patch("fm27.cli.Bridge.start", side_effect=BridgeError("not running")),
            redirect_stdout(out),
            redirect_stderr(err),
        ):
            code = cli.main(["status"])

        self.assertEqual(code, 1)
        self.assertIn("not running", err.getvalue())

    def test_watch_closes_the_bridge_on_interrupt(self) -> None:
        bridge = FakeBridge()
        out = io.StringIO()
        with (
            patch("fm27.cli.Bridge.start", return_value=bridge),
            patch("fm27.cli.time.sleep", side_effect=KeyboardInterrupt),
            redirect_stdout(out),
        ):
            code = cli.main(["watch"])

        self.assertEqual(code, 0)
        self.assertTrue(bridge.closed)
        self.assertIn("watching every 10 seconds", out.getvalue())
        self.assertIn("stopped", out.getvalue())

    def test_no_command_prints_help(self) -> None:
        out = io.StringIO()
        with redirect_stdout(out):
            code = cli.main([])

        self.assertEqual(code, 0)
        self.assertIn("usage: fm27", out.getvalue())


class ListenerTests(unittest.TestCase):
    def test_prints_a_nonempty_preview(self) -> None:
        out = io.StringIO()
        listener = cli.WatchListener(out)
        change = CaChange(
            uid=1,
            name="A B",
            address=4096,
            kind=0,
            age=230,
            current_ability=100,
            potential_ability=120,
            new_ca=101,
            ceiling=120,
        )

        listener.on_preview((change,), True)

        self.assertIn("New CA", out.getvalue())
        self.assertIn("1 would gain CA", out.getvalue())


if __name__ == "__main__":
    unittest.main()
