import unittest

from fm27.growth import AbilityAges, plan, validate_boost
from fm27.records import Player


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
        kind=0,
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

    def test_expected_pa_caps_the_horizon_at_three_years(self) -> None:
        # 15 岁还剩 9 年，但只按 3 年算：60 + 36 = 96。
        self.assertEqual(valid_ages().expected_pa(150, 60, 240, 1), 96)

    def test_expected_pa_uses_the_remaining_time_near_the_end(self) -> None:
        # 23.5 岁只剩 6 个月：140 + 6 = 146。
        self.assertEqual(valid_ages().expected_pa(235, 140, 180, 1), 146)

    def test_expected_pa_never_exceeds_pa(self) -> None:
        self.assertEqual(valid_ages().expected_pa(170, 80, 90, 1), 90)

    def test_expected_pa_equals_ca_past_growth_age(self) -> None:
        ages = valid_ages()

        self.assertEqual(ages.months_left(241), 0)
        self.assertEqual(ages.expected_pa(241, 120, 180, 1), 120)
        self.assertEqual(ages.expected_pa(241, 150, 120, 1), 150)

    def test_accepts_delta_from_one_to_two_hundred(self) -> None:
        validate_boost(1, valid_ages())
        validate_boost(200, valid_ages())
        for bad in (0, 201):
            with self.assertRaises(ValueError):
                validate_boost(bad, valid_ages())

    def test_accepts_ages_from_one_to_one_hundred(self) -> None:
        valid = valid_ages()
        for bad in (0, 101):
            with self.assertRaises(ValueError):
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
        with self.assertRaises(ValueError):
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

    def test_caps_old_players_at_the_expected_pa(self) -> None:
        changes = plan((player(1, 235, 140, 180),), 1, valid_ages())

        self.assertEqual(changes[0].expected_pa, 146)
        self.assertEqual(changes[0].ceiling, 146)
        self.assertEqual(changes[0].new_ca, 141)

    def test_old_players_stop_at_the_expected_pa(self) -> None:
        ages = valid_ages()
        ca = 140
        for age in range(235, 241):
            changes = plan((player(1, age, ca, 180),), 1, ages)
            if changes:
                ca = changes[0].new_ca

        self.assertEqual(ca, 146)

    def test_young_players_keep_growing_toward_epa(self) -> None:
        changes = plan((player(1, 170, 80, 180),), 1, valid_ages())

        self.assertEqual(changes[0].expected_pa, 116)
        self.assertEqual(changes[0].ceiling, 116)
        self.assertEqual(changes[0].new_ca, 81)


if __name__ == "__main__":
    unittest.main()
