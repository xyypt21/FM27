import unittest
from unittest.mock import patch

from fm27.bridge_session import Report
from fm27.config import DEFAULT_AGES
from fm27.controller import Controller
from fm27.protocol import BridgeError
from fm27.records import CaChange, Player, Status, WriteResult


def player(ca: int = 100, pa: int = 120) -> Player:
    return Player(
        uid=1,
        name="A B",
        address=4096,
        kind=0,
        age=230,
        current_ability=ca,
        potential_ability=pa,
        positions=(),
    )


class FakeBridge:
    def __init__(self) -> None:
        self.status_value = Status("2026-07-13", 1)
        self.status_error: Exception | None = None
        self.written: tuple[CaChange, ...] = ()

    def status(self) -> Status:
        if self.status_error is not None:
            raise self.status_error
        return self.status_value

    def players(self) -> tuple[Player, ...]:
        return (player(),)

    def write_ca(self, changes) -> WriteResult:
        self.written = tuple(changes)
        return WriteResult(
            written={change.uid: change.new_ca for change in changes},
            failed={},
        )


def controller_with(bridge: FakeBridge) -> tuple[Controller, list[str]]:
    logs: list[str] = []
    with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
        controller = Controller(logs.append)
        controller.tick()
    return controller, logs


class ControllerTests(unittest.TestCase):
    def test_tick_logs_start_watching(self) -> None:
        bridge = FakeBridge()
        _, logs = controller_with(bridge)

        self.assertIn("watching from 2026-07-13; loaded 1 players", logs)

    def test_tick_returns_the_status(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)
        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            report = controller.tick()

        self.assertEqual(report.status, bridge.status_value)

    def test_tick_writes_after_a_month_advance(self) -> None:
        bridge = FakeBridge()
        controller, logs = controller_with(bridge)
        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            controller.tick()
        bridge.status_value = Status("2026-08-13", 1)
        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            controller.tick()

        self.assertEqual([change.new_ca for change in bridge.written], [101])
        self.assertEqual(logs[-1], "2026-08-13: wrote CA for 1 players")
        self.assertFalse(any("would gain" in line for line in logs))

    def test_tick_reloads_after_a_save_load(self) -> None:
        bridge = FakeBridge()
        controller, logs = controller_with(bridge)
        bridge.status_value = Status("2026-07-13", 2)
        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            controller.tick()

        self.assertIn(
            "save loaded; reloaded 1 players, baseline reset to 2026-07-13",
            logs,
        )
        self.assertEqual(bridge.written, ())

    def test_tick_propagates_bridge_errors_without_reconnecting(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)
        bridge.status_error = BridgeError("bridge is gone")
        with (
            patch("fm27.bridge_session.Bridge.start") as start,
            self.assertRaisesRegex(BridgeError, "gone"),
        ):
            controller.tick()

        start.assert_not_called()

    def test_uses_constructor_settings(self) -> None:
        bridge = FakeBridge()
        ages = DEFAULT_AGES
        logs: list[str] = []
        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            controller = Controller(logs.append, 2, ages)
            controller.tick()
            bridge.status_value = Status("2026-08-13", 1)
            controller.tick()

        self.assertEqual([change.new_ca for change in bridge.written], [102])
        self.assertIn("growth settings", logs[0])
        self.assertIn("3 DC", logs[0])

    def test_update_changes_the_next_plan(self) -> None:
        bridge = FakeBridge()
        controller, logs = controller_with(bridge)
        controller.update(2, DEFAULT_AGES)
        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            bridge.status_value = Status("2026-08-13", 1)
            controller.tick()

        self.assertEqual([change.new_ca for change in bridge.written], [102])
        self.assertEqual(sum("growth settings" in line for line in logs), 2)

    def test_tick_plans_without_writing(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)

        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            report = controller.tick()

        self.assertEqual([change.new_ca for change in report.changes], [101])
        self.assertEqual(bridge.written, ())

    def test_tick_returns_nothing_before_a_save_is_loaded(self) -> None:
        bridge = FakeBridge()
        bridge.status_value = Status(None, None)
        logs: list[str] = []

        with patch("fm27.bridge_session.Bridge.start", return_value=bridge):
            controller = Controller(logs.append)
            report = controller.tick()

        self.assertEqual(
            report,
            Report(Status(None, None), (), (), None, (), (), 0),
        )
        self.assertEqual(bridge.written, ())

    def test_tick_starts_the_bridge(self) -> None:
        bridge = FakeBridge()
        logs: list[str] = []

        with patch("fm27.bridge_session.Bridge.start", return_value=bridge) as start:
            controller = Controller(logs.append)
            report = controller.tick()

        start.assert_called_once()
        self.assertEqual(len(report.changes), 1)
        self.assertIn("started the bridge; connecting read-only", logs)


if __name__ == "__main__":
    unittest.main()
