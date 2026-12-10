import unittest

from fm27.model import Change, Player, Status, format_age


class ModelTests(unittest.TestCase):
    def test_formats_tenths_of_a_year(self) -> None:
        self.assertEqual(format_age(0), "0.0")
        self.assertEqual(format_age(245), "24.5")
        self.assertEqual(format_age(1000), "100.0")

    def test_status_defaults_to_not_connected(self) -> None:
        status = Status.from_raw({})

        self.assertFalse(status.connected)
        self.assertIsNone(status.game_date)
        self.assertIsNone(status.loads)
        self.assertFalse(status.writable)

    def test_reads_status_fields(self) -> None:
        status = Status.from_raw(
            {
                "connected": True,
                "game_date": "2026-07-13",
                "loads": 3,
                "writable": False,
            }
        )

        self.assertTrue(status.connected)
        self.assertEqual(status.game_date, "2026-07-13")
        self.assertEqual(status.loads, 3)

    def test_reads_player(self) -> None:
        player = Player.from_raw(
            {
                "uid": 1,
                "name": "A B",
                "address": 4096,
                "kind": 0,
                "age": 245,
                "current_ability": 100,
                "potential_ability": 120,
            }
        )

        self.assertEqual(player.uid, 1)
        self.assertEqual(player.age_text, "24.5")
        self.assertEqual(player.kind_text, "Player")

    def test_reads_change(self) -> None:
        change = Change.from_raw(
            {
                "uid": 1,
                "name": "A B",
                "address": 4096,
                "kind": 0,
                "age": 245,
                "current_ability": 100,
                "new_ca": 102,
                "potential_ability": 120,
            }
        )

        self.assertEqual(change.current_ability, 100)
        self.assertEqual(change.new_ca, 102)
        self.assertEqual(change.ceiling, 120)


if __name__ == "__main__":
    unittest.main()
