import unittest

from fm27.records import Player, Status


def player(age: int) -> Player:
    return Player(
        uid=1,
        name="A B",
        address=4096,
        kind=0,
        age=age,
        current_ability=100,
        potential_ability=120,
        positions=("dc", "dm"),
    )


class ModelTests(unittest.TestCase):
    def test_formats_tenths_of_a_year(self) -> None:
        self.assertEqual(player(0).age_text, "0.0")
        self.assertEqual(player(245).age_text, "24.5")
        self.assertEqual(player(1000).age_text, "100.0")

    def test_status_defaults_to_no_date(self) -> None:
        status = Status.from_raw({})

        self.assertIsNone(status.game_date)
        self.assertIsNone(status.loads)

    def test_reads_status_fields(self) -> None:
        status = Status.from_raw(
            {
                "game_date": "2026-07-13",
                "loads": 3,
            }
        )

        self.assertEqual(status.game_date, "2026-07-13")
        self.assertEqual(status.loads, 3)
        self.assertEqual(status.year, 2026)
        self.assertEqual(status.month, 7)

    def test_marks_an_invalid_date(self) -> None:
        self.assertIsNone(Status(None, 3).year)
        self.assertIsNone(Status("not a date", 3).month)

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
                "positions": ["dc", "dm"],
                "loan": "in",
            }
        )

        self.assertEqual(player.uid, 1)
        self.assertEqual(player.age_text, "24.5")
        self.assertEqual(player.positions, ("dc", "dm"))
        self.assertEqual(player.loan, "in")

    def test_player_without_loan_is_not_on_loan(self) -> None:
        self.assertIsNone(player(245).loan)


if __name__ == "__main__":
    unittest.main()
