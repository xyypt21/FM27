import unittest
from unittest.mock import patch

from fm27.boost import DEFAULT_AGES, plan
from fm27.controller import Controller
from fm27.model import CaChange, Player, Status, WriteResult


def player(ca: int = 100, pa: int = 120) -> Player:
    return Player(
        uid=1,
        name="A B",
        address=4096,
        kind=0,
        age=230,
        current_ability=ca,
        potential_ability=pa,
    )


class Listener:
    def __init__(self) -> None:
        self.logs: list[str] = []

    def on_log(self, message: str) -> None:
        self.logs.append(message)


class FakeBridge:
    def __init__(self) -> None:
        self.status_value = Status("2026-07-13", 1)
        self.closed = False
        self.written: tuple[CaChange, ...] = ()

    def status(self) -> Status:
        return self.status_value

    def players(self) -> tuple[Player, ...]:
        return (player(),)

    def write_ca(self, changes) -> WriteResult:
        self.written = tuple(changes)
        return WriteResult(
            written={change.uid: change.new_ca for change in changes},
            failed={},
        )

    def close(self) -> None:
        self.closed = True


def controller_with(bridge: FakeBridge) -> tuple[Controller, Listener]:
    listener = Listener()
    with patch("fm27.controller.Bridge.start", return_value=bridge):
        controller = Controller(listener)
        controller.tick()
    return controller, listener


class ControllerTests(unittest.TestCase):
    def test_tick_logs_loaded_players(self) -> None:
        bridge = FakeBridge()
        _, listener = controller_with(bridge)

        self.assertIn("loaded 1 players; 1 would gain CA", listener.logs)

    def test_write_pending_writes_the_plan(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)
        changes = plan((player(),), 1, DEFAULT_AGES)

        controller.write_pending(changes)

        self.assertEqual([change.new_ca for change in bridge.written], [101])
        with self.assertRaisesRegex(RuntimeError, "nothing to write"):
            controller.write_pending(changes)

    def test_write_pending_rejects_a_changed_state(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)
        changes = plan((player(),), 1, DEFAULT_AGES)

        bridge.status_value = Status("2026-08-13", 1)

        with self.assertRaisesRegex(RuntimeError, "plan again"):
            controller.write_pending(changes)

    def test_tick_writes_after_a_month_advance(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)
        with patch("fm27.controller.Bridge.start", return_value=bridge):
            controller.tick()
        bridge.status_value = Status("2026-08-13", 1)
        with patch("fm27.controller.Bridge.start", return_value=bridge):
            controller.tick()

        self.assertEqual([change.new_ca for change in bridge.written], [101])

    def test_uses_constructor_settings(self) -> None:
        bridge = FakeBridge()
        ages = DEFAULT_AGES
        listener = Listener()
        with patch("fm27.controller.Bridge.start", return_value=bridge):
            controller = Controller(listener, 2, ages)
            controller.tick()
            bridge.status_value = Status("2026-08-13", 1)
            controller.tick()

        self.assertEqual([change.new_ca for change in bridge.written], [102])
        self.assertIn("growth settings", listener.logs[0])


if __name__ == "__main__":
    unittest.main()
