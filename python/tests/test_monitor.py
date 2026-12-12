import unittest

from fm27.monitor import (
    MonthError,
    is_loaded,
    load_changed,
    month_step,
)
from fm27.records import Status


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
        self.assertEqual(month_step(previous, status(2026, 8, 3)), 1)
        self.assertEqual(
            month_step(status(2026, 12, 3), status(2027, 1, 3)),
            1,
        )
        self.assertEqual(month_step(previous, status(2026, 7, 3)), 0)

    def test_rejects_a_status_that_is_not_loaded(self) -> None:
        with self.assertRaises(ValueError):
            month_step(Status(None, 3), status(2026, 8, 3))
        with self.assertRaises(ValueError):
            month_step(status(2026, 7, 3), Status("2026-08-13", None))

    def test_detects_a_changed_save_counter(self) -> None:
        previous = status(2026, 7, 7)
        self.assertTrue(load_changed(previous, status(2026, 7, 8)))
        self.assertTrue(load_changed(previous, status(2026, 7, 1)))
        self.assertFalse(load_changed(previous, status(2026, 7, 7)))
        self.assertFalse(load_changed(previous, status(2026, 7, None)))
        self.assertFalse(load_changed(status(2026, 7, None), status(2026, 7, 7)))


class MonthStepTests(unittest.TestCase):
    def test_an_unchanged_month_is_unchanged(self) -> None:
        previous = status(2026, 7, 3)
        current = status(2026, 7, 3)
        self.assertEqual(month_step(previous, current), 0)

    def test_a_save_counter_change_does_not_change_the_month_step(self) -> None:
        previous = status(2026, 7, 3)
        current = status(2026, 8, 4)
        self.assertTrue(load_changed(previous, current))
        self.assertEqual(month_step(previous, current), 1)

    def test_one_month_advance(self) -> None:
        previous = status(2026, 12, 3)
        current = status(2027, 1, 3)
        self.assertEqual(month_step(previous, current), 1)

    def test_a_month_jump_is_an_error(self) -> None:
        previous = status(2026, 7, 3)
        current = status(2026, 9, 3)
        with self.assertRaises(MonthError):
            month_step(previous, current)

    def test_a_backwards_date_is_an_error(self) -> None:
        previous = status(2026, 9, 3)
        current = status(2026, 7, 3)
        with self.assertRaises(MonthError):
            month_step(previous, current)


if __name__ == "__main__":
    unittest.main()
