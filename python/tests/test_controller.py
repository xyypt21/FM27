import unittest
from unittest.mock import patch

from fm27.controller import Controller, same_state
from fm27.model import (
    Change,
    Player,
    Status,
    WriteResult,
    Written,
)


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
        self.statuses: list[Status | None] = []
        self.counts: list[tuple[int, int]] = []
        self.previews: list[tuple[Change, ...]] = []
        self.selects: list[bool] = []
        self.logs: list[str] = []

    def on_status(self, status: Status | None) -> None:
        self.statuses.append(status)

    def on_counts(self, players: int, changes: int) -> None:
        self.counts.append((players, changes))

    def on_preview(self, changes, select: bool) -> None:
        self.previews.append(tuple(changes))
        self.selects.append(select)

    def on_log(self, message: str) -> None:
        self.logs.append(message)


class FakeBridge:
    def __init__(self) -> None:
        self.status_value = Status("2026-07-13", 1)
        self.closed = False
        self.written: tuple[Change, ...] = ()

    def status(self) -> Status:
        return self.status_value

    def players(self) -> tuple[Player, ...]:
        return (player(),)

    def write_ca(self, changes) -> WriteResult:
        self.written = tuple(changes)
        return WriteResult(
            written=tuple(
                Written(uid=change.uid, new_ca=change.new_ca) for change in changes
            ),
            failed=(),
        )

    def close(self) -> None:
        self.closed = True


def controller_with(bridge: FakeBridge) -> tuple[Controller, Listener]:
    listener = Listener()
    with patch("fm27.controller.Bridge.start", return_value=bridge):
        controller = Controller(listener)
        controller.refresh()
    return controller, listener


class SameStateTests(unittest.TestCase):
    def test_compares_date_and_loads(self) -> None:
        self.assertTrue(
            same_state(Status("2026-07-13", 1), Status("2026-07-13", 1))
        )
        self.assertFalse(
            same_state(Status("2026-07-13", 1), Status("2026-07-13", 2))
        )

    def test_requires_a_date(self) -> None:
        self.assertFalse(same_state(Status(None, 1), Status(None, 1)))


class ControllerTests(unittest.TestCase):
    def test_refresh_reads_players_and_previews(self) -> None:
        bridge = FakeBridge()
        controller, listener = controller_with(bridge)

        self.assertEqual(listener.counts[-1], (1, 1))
        self.assertEqual(listener.selects[-1], True)
        self.assertEqual(listener.previews[-1][0].new_ca, 101)
        self.assertEqual(controller.settings()[0], 1)

    def test_write_pending_writes_the_preview(self) -> None:
        bridge = FakeBridge()
        controller, listener = controller_with(bridge)

        controller.write_pending()

        self.assertEqual([change.new_ca for change in bridge.written], [101])
        self.assertEqual(listener.counts[-1], (1, 0))

    def test_tick_writes_after_a_month_advance(self) -> None:
        bridge = FakeBridge()
        controller, _ = controller_with(bridge)
        with patch("fm27.controller.Bridge.start", return_value=bridge):
            controller.tick()
        bridge.status_value = Status("2026-08-13", 1)
        with patch("fm27.controller.Bridge.start", return_value=bridge):
            controller.tick()

        self.assertEqual([change.new_ca for change in bridge.written], [101])

    def test_apply_settings_stores_the_values(self) -> None:
        bridge = FakeBridge()
        controller, listener = controller_with(bridge)
        ages = controller.settings()[1]

        controller.apply_settings(2, ages)

        self.assertEqual(controller.settings(), (2, ages))
        self.assertIn("growth settings", listener.logs[-1])


if __name__ == "__main__":
    unittest.main()
