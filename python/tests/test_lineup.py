import unittest

from fm27.config import DEFAULT_FORMATION
from fm27.growth import Ages
from fm27.lineup import (
    FORMATION_TOTAL,
    LineupRow,
    build,
    slots,
    validate_formation,
)
from fm27.records import Player


def ages() -> Ages:
    return (24, 22, 20, 18)


def player(
    uid: int,
    ca: int,
    positions: tuple[str, ...],
    age: int = 200,
    pa: int = 200,
) -> Player:
    return Player(
        uid=uid,
        name=f"Player {uid}",
        address=uid * 4096,
        kind=0,
        age=age,
        current_ability=ca,
        potential_ability=pa,
        positions=positions,
    )


def formation(**counts: int) -> tuple[tuple[str, int], ...]:
    base = {position: 0 for position, _ in DEFAULT_FORMATION}
    base.update(counts)
    return tuple(base.items())


class FormationTests(unittest.TestCase):
    def test_default_adds_up_to_eleven(self) -> None:
        validate_formation(DEFAULT_FORMATION)

        self.assertEqual(
            sum(count for _, count in DEFAULT_FORMATION), FORMATION_TOTAL
        )

    def test_rejects_a_wrong_total(self) -> None:
        with self.assertRaisesRegex(ValueError, "add up to 11"):
            validate_formation(formation(gk=1, dc=3))

    def test_rejects_an_unknown_position(self) -> None:
        bad = formation(gk=1, dc=3, mc=2, st=5)
        with self.assertRaisesRegex(ValueError, "unknown"):
            validate_formation((*bad, ("xx", 0)))

    def test_rejects_duplicates(self) -> None:
        bad = (*formation(gk=1, dc=3, mc=2, st=5), ("st", 0))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            validate_formation(bad)

    def test_rejects_a_negative_count(self) -> None:
        with self.assertRaisesRegex(ValueError, "negative"):
            validate_formation(formation(gk=12, dc=-1))

    def test_goalkeeper_always_has_two_slots(self) -> None:
        self.assertEqual(slots("gk", 1), 2)
        self.assertEqual(slots("gk", 3), 2)
        self.assertEqual(slots("dc", 3), 8)
        self.assertEqual(slots("mc", 2), 6)


class BuildTests(unittest.TestCase):
    def test_ranks_each_position_by_expected_ca(self) -> None:
        players = (
            player(1, 100, ("dc",)),
            player(2, 110, ("dc", "dm")),
            player(3, 90, ("gk",)),
        )

        lines = build(players, DEFAULT_FORMATION, 1, ages())
        dc = [line for line in lines if line.position == "dc"]
        gk = [line for line in lines if line.position == "gk"]

        self.assertEqual([row.name for row in dc[:2]], ["Player 2", "Player 1"])
        self.assertEqual([row.expected_ca for row in dc[:2]], [122, 112])
        self.assertEqual([row.expected_pa for row in dc[:2]], [146, 136])
        self.assertEqual(len(dc), slots("dc", 3))
        self.assertEqual(gk[0].name, "Player 3")

    def test_breaks_eca_ties_by_expected_pa(self) -> None:
        players = (
            player(1, 110, ("dc",), age=230),
            player(2, 110, ("dc",), age=200),
        )

        lines = build(players, DEFAULT_FORMATION, 1, ages())
        dc = [line for line in lines if line.position == "dc"]

        self.assertEqual([row.name for row in dc[:2]], ["Player 2", "Player 1"])
        self.assertEqual([row.expected_ca for row in dc[:2]], [122, 122])
        self.assertEqual([row.expected_pa for row in dc[:2]], [146, 122])

    def test_a_player_can_appear_in_several_positions(self) -> None:
        players = (player(1, 110, ("dc", "dm")),)
        custom = tuple(
            (
                position,
                1
                if position in ("dm", "mc")
                else count,
            )
            for position, count in DEFAULT_FORMATION
        )

        lines = build(players, custom, 1, ages())
        positions = {line.position for line in lines}
        dc = next(line for line in lines if line.position == "dc")
        dm = next(line for line in lines if line.position == "dm")

        self.assertIn("dc", positions)
        self.assertIn("dm", positions)
        self.assertEqual(dc.name, dm.name)
        self.assertEqual(dc.expected_ca, dm.expected_ca)

    def test_old_players_keep_their_current_ability(self) -> None:
        players = (player(1, 140, ("st",), age=250),)

        lines = build(players, DEFAULT_FORMATION, 1, ages())
        st = next(line for line in lines if line.position == "st")

        self.assertEqual(st.expected_ca, 140)
        self.assertEqual(st.expected_pa, 140)

    def test_leaves_unfilled_slots_blank(self) -> None:
        players = (player(1, 100, ("dc",)),)

        lines = build(players, DEFAULT_FORMATION, 1, ages())
        dc = [line for line in lines if line.position == "dc"]

        self.assertEqual(len(dc), slots("dc", 3))
        self.assertEqual(dc[0].name, "Player 1")
        self.assertTrue(all(row.name is None for row in dc[1:]))

    def test_skips_positions_with_no_players_in_the_formation(self) -> None:
        lines = build((), DEFAULT_FORMATION, 1, ages())

        self.assertEqual(
            list(dict.fromkeys(line.position for line in lines)),
            ["gk", "dl", "dc", "dr", "mc", "aml", "amr", "st"],
        )
        self.assertTrue(all(line.name is None for line in lines))

    def test_returns_lineup_rows_with_display_fields(self) -> None:
        lines = build((player(7, 110, ("dc",)),), DEFAULT_FORMATION, 1, ages())

        entry = next(line for line in lines if line.position == "dc")

        self.assertEqual(
            entry,
            LineupRow(
                position="dc",
                slot=1,
                name="Player 7",
                age="20.0",
                expected_ca=122,
                expected_pa=146,
            ),
        )


if __name__ == "__main__":
    unittest.main()
