import unittest

from fm27.config import (
    DEFAULT_FORMATION,
    FORMATION_TOTAL,
    validate_formation,
)
from fm27.growth import Ages, rate
from fm27.lineup import BuyRow, LineupRow, SellRow, build, buy, sell, slots
from fm27.records import Player


def ages() -> Ages:
    return (24, 22, 20, 18)


def player(
    uid: int,
    ca: int,
    positions: tuple[str, ...],
    age: int = 200,
    pa: int = 200,
    loan: str | None = None,
) -> Player:
    raw = Player(
        uid=uid,
        name=f"Player {uid}",
        address=uid * 4096,
        kind=0,
        age=age,
        current_ability=ca,
        potential_ability=pa,
        positions=positions,
        loan=loan,
    )
    return rate((raw,), 1, ages())[0]


def formation(**counts: int) -> tuple[tuple[str, int], ...]:
    base = {position: 0 for position, _ in DEFAULT_FORMATION}
    base.update(counts)
    return tuple(base.items())


def rated(uid: int, eca: int, epa: int, position: str = "mc") -> Player:
    return Player(
        uid=uid,
        name=f"Player {uid}",
        address=uid * 4096,
        kind=0,
        age=200,
        current_ability=100,
        potential_ability=200,
        positions=(position,),
        ceiling=epa,
        expected_pa=epa,
        expected_ca=eca,
    )


def lineup_row(
    position: str,
    slot: int,
    eca: int,
    epa: int | None = None,
    uid: int = 0,
) -> LineupRow:
    return LineupRow(
        position=position,
        slot=slot,
        name=f"{position} {slot}",
        age="20.0",
        expected_ca=eca,
        expected_pa=eca if epa is None else epa,
        uid=uid,
    )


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

        lines = build(players, DEFAULT_FORMATION)
        dc = [line for line in lines if line.position == "dc"]
        gk = [line for line in lines if line.position == "gk"]

        self.assertEqual([row.name for row in dc[:2]], ["Player 2", "Player 1"])
        self.assertEqual([row.expected_ca for row in dc[:2]], [122, 112])
        self.assertEqual([row.expected_pa for row in dc[:2]], [146, 136])
        self.assertEqual(len(dc), 2)
        self.assertEqual(gk[0].name, "Player 3")

    def test_breaks_eca_ties_by_expected_pa(self) -> None:
        players = (
            player(1, 110, ("dc",), age=230),
            player(2, 110, ("dc",), age=200),
        )

        lines = build(players, DEFAULT_FORMATION)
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

        lines = build(players, custom)
        positions = {line.position for line in lines}
        dc = next(line for line in lines if line.position == "dc")
        dm = next(line for line in lines if line.position == "dm")

        self.assertIn("dc", positions)
        self.assertIn("dm", positions)
        self.assertEqual(dc.name, dm.name)
        self.assertEqual(dc.expected_ca, dm.expected_ca)

    def test_leaves_out_players_loaned_to_another_club(self) -> None:
        players = (
            player(1, 120, ("dc",)),
            player(2, 130, ("dc",), loan="out"),
            player(3, 140, ("dc",), loan="in"),
        )

        dc = [
            line.name
            for line in build(players, DEFAULT_FORMATION)
            if line.position == "dc"
        ]

        self.assertEqual(dc, ["Player 3", "Player 1"])

    def test_old_players_keep_their_current_ability(self) -> None:
        players = (player(1, 140, ("st",), age=250),)

        lines = build(players, DEFAULT_FORMATION)
        st = next(line for line in lines if line.position == "st")

        self.assertEqual(st.expected_ca, 140)
        self.assertEqual(st.expected_pa, 140)

    def test_reserves_the_last_slot_for_the_best_epa_wildcard(self) -> None:
        players = (
            rated(1, 130, 140),
            rated(2, 125, 150),
            rated(3, 120, 160),
            rated(4, 115, 170),
            rated(5, 110, 180),
            rated(6, 105, 300),
            rated(7, 100, 200),
        )

        lines = build(players, DEFAULT_FORMATION)
        mc = [line for line in lines if line.position == "mc"]

        self.assertEqual(
            [line.name for line in mc],
            [
                "Player 1",
                "Player 2",
                "Player 3",
                "Player 4",
                "Player 5",
                "Player 6",
            ],
        )
        self.assertEqual([line.slot for line in mc], [1, 2, 3, 4, 5, 6])

    def test_epa_wildcard_does_not_repeat_an_eca_pick(self) -> None:
        players = (
            rated(1, 130, 300),
            rated(2, 125, 200),
            rated(3, 120, 190),
            rated(4, 115, 180),
            rated(5, 110, 170),
            rated(6, 100, 160),
        )

        lines = build(players, DEFAULT_FORMATION)
        names = [line.name for line in lines if line.position == "mc"]

        self.assertEqual(names, [f"Player {uid}" for uid in range(1, 7)])
        self.assertEqual(len(names), len(set(names)))

    def test_returns_only_filled_slots(self) -> None:
        players = (player(1, 100, ("dc",)),)

        lines = build(players, DEFAULT_FORMATION)
        dc = [line for line in lines if line.position == "dc"]

        self.assertEqual(len(dc), 1)
        self.assertEqual(dc[0].slot, 1)

    def test_skips_positions_with_no_players_in_the_formation(self) -> None:
        players = (player(1, 100, ("dc", "dm")),)

        lines = build(players, DEFAULT_FORMATION)

        self.assertEqual({line.position for line in lines}, {"dc"})

    def test_returns_lineup_rows_with_display_fields(self) -> None:
        lines = build((player(7, 110, ("dc",)),), DEFAULT_FORMATION)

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
                uid=7,
            ),
        )


class BuyTests(unittest.TestCase):
    def test_ranks_positions_by_their_deficit_below_the_threshold(self) -> None:
        rows = (
            lineup_row("dc", 1, 200, epa=100),
            lineup_row("dc", 2, 200, epa=105),
            lineup_row("st", 1, 200, epa=101),
            lineup_row("st", 2, 200, epa=106),
            lineup_row("gk", 1, 200, epa=102),
            lineup_row("gk", 2, 200, epa=107),
            lineup_row("mc", 1, 200, epa=103),
            lineup_row("mc", 2, 200, epa=108),
            lineup_row("aml", 1, 200, epa=104),
            lineup_row("aml", 2, 200, epa=109),
        )

        threshold, ranked = buy(rows)

        self.assertEqual(threshold, 102)
        self.assertEqual(
            ranked,
            (
                BuyRow("dc", 2),
                BuyRow("st", 1),
            ),
        )

    def test_returns_nothing_without_lineup_rows(self) -> None:
        self.assertEqual(buy(()), (None, ()))

    def test_leaves_out_rows_at_the_threshold(self) -> None:
        rows = (
            lineup_row("dc", 1, 200, epa=100),
            lineup_row("dc", 2, 200, epa=101),
            lineup_row("st", 1, 200, epa=101),
            lineup_row("st", 2, 200, epa=102),
            lineup_row("gk", 1, 200, epa=102),
            lineup_row("gk", 2, 200, epa=103),
            lineup_row("mc", 1, 200, epa=103),
            lineup_row("mc", 2, 200, epa=104),
            lineup_row("aml", 1, 200, epa=104),
            lineup_row("aml", 2, 200, epa=105),
        )

        threshold, ranked = buy(rows)

        self.assertEqual(threshold, 101)
        self.assertEqual(ranked, (BuyRow("dc", 1),))


class SellTests(unittest.TestCase):
    def rows(self) -> tuple[LineupRow, ...]:
        return tuple(
            lineup_row("dc", slot, 200, epa=100 + slot, uid=100 + slot)
            for slot in range(1, 11)
        )

    def test_lists_old_players_outside_the_lineup(self) -> None:
        players = (
            player(1, 100, ("dc",), age=240),
            player(2, 50, ("dc",), age=220),
            player(3, 100, ("dc",), age=220),
            player(104, 100, ("dc",), age=240),
            player(5, 100, ("dc",), age=180),
        )

        rows = self.rows()
        sells = sell(players, rows, ages(), buy(rows)[0])

        self.assertEqual(
            sells,
            (
                SellRow("Player 1", "24.0", ("dc",), 100, 100),
                SellRow("Player 2", "22.0", ("dc",), 62, 74),
            ),
        )

    def test_ignores_players_already_in_the_lineup(self) -> None:
        players = (player(101, 100, ("dc",), age=240),)

        rows = self.rows()
        self.assertEqual(sell(players, rows, ages(), buy(rows)[0]), ())

    def test_ignores_players_loaned_to_another_club(self) -> None:
        players = (player(1, 100, ("dc",), age=240, loan="out"),)

        rows = self.rows()
        self.assertEqual(sell(players, rows, ages(), buy(rows)[0]), ())

    def test_needs_a_buy_threshold_for_the_ninety_age_rule(self) -> None:
        players = (player(2, 100, ("dc",), age=220),)

        self.assertEqual(sell(players, (), ages(), None), ())


if __name__ == "__main__":
    unittest.main()
