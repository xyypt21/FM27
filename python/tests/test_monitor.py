import unittest

from fm27.model import Observation, Status
from fm27.monitor import MonthAction, MonthError, compare


def observation(year: int, month: int, loads: int | None) -> Observation:
    return Observation(year=year, month=month, loads=loads)


class ObservationTests(unittest.TestCase):
    def test_labels_the_month(self) -> None:
        self.assertEqual(observation(2026, 7, None).label(), "2026-07")
        self.assertEqual(observation(2027, 1, None).label(), "2027-01")

    def test_measures_the_month_gap(self) -> None:
        previous = observation(2026, 7, 3)
        self.assertEqual(observation(2026, 8, 3).months_since(previous), 1)
        self.assertEqual(
            observation(2027, 1, 3).months_since(
                observation(2026, 12, None)
            ),
            1,
        )
        self.assertEqual(observation(2026, 9, 3).months_since(previous), 2)
        self.assertEqual(observation(2026, 6, 3).months_since(previous), -1)

    def test_detects_a_changed_save_counter(self) -> None:
        previous = observation(2026, 7, 7)
        self.assertTrue(observation(2026, 7, 8).load_changed(previous))
        self.assertTrue(observation(2026, 7, 1).load_changed(previous))
        self.assertFalse(observation(2026, 7, 7).load_changed(previous))
        self.assertFalse(observation(2026, 7, None).load_changed(previous))
        self.assertFalse(
            observation(2026, 7, 7).load_changed(observation(2026, 7, None))
        )

    def test_builds_from_status(self) -> None:
        status = Status(True, "2026-07-13", 3, False)
        self.assertEqual(Observation.from_status(status), observation(2026, 7, 3))

    def test_ignores_a_missing_date(self) -> None:
        self.assertIsNone(Observation.from_status(Status(True, None, 3, False)))
        self.assertIsNone(
            Observation.from_status(Status(False, "2026-07-13", 3, False))
        )
        self.assertIsNone(
            Observation.from_status(Status(True, "not a date", 3, False))
        )


class CompareTests(unittest.TestCase):
    def test_an_unchanged_month_is_unchanged(self) -> None:
        previous = observation(2026, 7, 3)
        current = observation(2026, 7, 3)
        self.assertIs(compare(previous, current), MonthAction.UNCHANGED)

    def test_a_save_load_resets_before_the_month_comparison(self) -> None:
        previous = observation(2026, 7, 3)
        current = observation(2026, 9, 4)
        self.assertIs(compare(previous, current), MonthAction.LOADED)

    def test_one_month_advance(self) -> None:
        previous = observation(2026, 12, 3)
        current = observation(2027, 1, 3)
        self.assertIs(compare(previous, current), MonthAction.ADVANCED)

    def test_a_month_jump_is_an_error(self) -> None:
        previous = observation(2026, 7, 3)
        current = observation(2026, 9, 3)
        with self.assertRaises(MonthError):
            compare(previous, current)

    def test_a_backwards_date_is_an_error(self) -> None:
        previous = observation(2026, 9, 3)
        current = observation(2026, 7, 3)
        with self.assertRaises(MonthError):
            compare(previous, current)


if __name__ == "__main__":
    unittest.main()
