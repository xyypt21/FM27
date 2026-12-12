import unittest

from fm27.model import Status
from fm27.monitor import (
    MonthAction,
    MonthError,
    compare,
    is_loaded,
    load_changed,
    months_since,
)


def status(year: int, month: int, loads: int | None) -> Status:
    return Status(f"{year:04}-{month:02}-13", loads)


class StatusMonthTests(unittest.TestCase):
    def test_requires_a_date_and_a_load_count(self) -> None:
        self.assertTrue(is_loaded(status(2026, 7, 3)))
        self.assertFalse(is_loaded(Status(None, 3)))
        self.assertFalse(is_loaded(Status("2026-07-13", None)))
        self.assertFalse(is_loaded(Status("not a date", 3)))

    def test_measures_the_month_gap(self) -> None:
        previous = status(2026, 7, 3)
        self.assertEqual(months_since(previous, status(2026, 8, 3)), 1)
        self.assertEqual(
            months_since(status(2026, 12, None), status(2027, 1, 3)),
            1,
        )
        self.assertEqual(months_since(previous, status(2026, 9, 3)), 2)
        self.assertEqual(months_since(previous, status(2026, 6, 3)), -1)

    def test_detects_a_changed_save_counter(self) -> None:
        previous = status(2026, 7, 7)
        self.assertTrue(load_changed(previous, status(2026, 7, 8)))
        self.assertTrue(load_changed(previous, status(2026, 7, 1)))
        self.assertFalse(load_changed(previous, status(2026, 7, 7)))
        self.assertFalse(load_changed(previous, status(2026, 7, None)))
        self.assertFalse(load_changed(status(2026, 7, None), status(2026, 7, 7)))


class CompareTests(unittest.TestCase):
    def test_an_unchanged_month_is_unchanged(self) -> None:
        previous = status(2026, 7, 3)
        current = status(2026, 7, 3)
        self.assertIs(compare(previous, current), MonthAction.UNCHANGED)

    def test_a_save_load_resets_before_the_month_comparison(self) -> None:
        previous = status(2026, 7, 3)
        current = status(2026, 9, 4)
        self.assertIs(compare(previous, current), MonthAction.LOADED)

    def test_one_month_advance(self) -> None:
        previous = status(2026, 12, 3)
        current = status(2027, 1, 3)
        self.assertIs(compare(previous, current), MonthAction.ADVANCED)

    def test_a_month_jump_is_an_error(self) -> None:
        previous = status(2026, 7, 3)
        current = status(2026, 9, 3)
        with self.assertRaises(MonthError):
            compare(previous, current)

    def test_a_backwards_date_is_an_error(self) -> None:
        previous = status(2026, 9, 3)
        current = status(2026, 7, 3)
        with self.assertRaises(MonthError):
            compare(previous, current)


if __name__ == "__main__":
    unittest.main()
