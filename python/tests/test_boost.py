import unittest

from fm27.boost import AbilityAges, BoostError, plan, validate_boost
from fm27.model import Player


def valid_ages() -> AbilityAges:
    return AbilityAges(
        growth_age=24,
        ninety_age=22,
        eighty_age=20,
        seventy_age=18,
    )


def player(uid: int, age: int, ca: int, pa: int) -> Player:
    return Player(
        uid=uid,
        name=f"Player {uid}",
        address=uid * 4096,
        kind="actual",
        age=age,
        current_ability=ca,
        potential_ability=pa,
    )


class AbilityAgesTests(unittest.TestCase):
    def test_uses_age_tiers_on_the_decimal_age(self) -> None:
        ages = AbilityAges(
            growth_age=23,
            ninety_age=21,
            eighty_age=19,
            seventy_age=17,
        )

        self.assertEqual(ages.ceiling(170, 100), 70)
        self.assertEqual(ages.ceiling(171, 100), 80)
        self.assertEqual(ages.ceiling(190, 100), 80)
        self.assertEqual(ages.ceiling(191, 100), 90)
        self.assertEqual(ages.ceiling(210, 100), 90)
        self.assertEqual(ages.ceiling(211, 100), 100)
        self.assertEqual(ages.ceiling(230, 100), 100)
        self.assertIsNone(ages.ceiling(231, 100))

    def test_accepts_delta_from_one_to_two_hundred(self) -> None:
        self.assertEqual(validate_boost(1, valid_ages()), valid_ages())
        self.assertEqual(validate_boost(200, valid_ages()), valid_ages())
        for bad in (0, 201):
            with self.assertRaises(BoostError):
                validate_boost(bad, valid_ages())

    def test_accepts_ages_from_one_to_one_hundred(self) -> None:
        valid = valid_ages()
        for bad in (0, 101):
            with self.assertRaises(BoostError):
                validate_boost(
                    1,
                    AbilityAges(
                        growth_age=valid.growth_age,
                        ninety_age=valid.ninety_age,
                        eighty_age=valid.eighty_age,
                        seventy_age=bad,
                    ),
                )

    def test_rejects_age_tiers_out_of_order(self) -> None:
        valid = valid_ages()
        with self.assertRaises(BoostError):
            validate_boost(
                1,
                AbilityAges(
                    growth_age=17,
                    ninety_age=valid.ninety_age,
                    eighty_age=valid.eighty_age,
                    seventy_age=valid.seventy_age,
                ),
            )


class PlanTests(unittest.TestCase):
    def test_plans_only_growth_below_the_ceiling(self) -> None:
        ages = AbilityAges(
            growth_age=23,
            ninety_age=21,
            eighty_age=19,
            seventy_age=17,
        )
        players = (
            player(1, 170, 68, 100),
            player(2, 231, 100, 140),
            player(3, 230, 100, 100),
            player(4, 190, 50, 100),
        )

        changes = plan(players, 2, ages)

        self.assertEqual([change.uid for change in changes], [1, 4])
        self.assertEqual(changes[0].new_ca, 70)
        self.assertEqual(changes[1].new_ca, 52)

    def test_returns_nothing_when_everyone_is_at_the_ceiling(self) -> None:
        ages = valid_ages()
        players = (
            player(1, 240, 100, 100),
            player(2, 250, 100, 100),
        )

        self.assertEqual(plan(players, 1, ages), ())

    def test_never_lowers_ca_above_the_ceiling(self) -> None:
        ages = valid_ages()
        players = (player(1, 180, 90, 100),)

        self.assertEqual(plan(players, 5, ages), ())


if __name__ == "__main__":
    unittest.main()
