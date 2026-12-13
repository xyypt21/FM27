import unittest

from fm27.growth import Ages, forecast, plan, rate, validate_boost
from fm27.records import CaChange, Player


def valid_ages() -> Ages:
    return (24, 22, 20, 18)


def player(uid: int, age: int, ca: int, pa: int) -> Player:
    return Player(
        uid=uid,
        name=f"Player {uid}",
        address=uid * 4096,
        kind=0,
        age=age,
        current_ability=ca,
        potential_ability=pa,
        positions=(),
    )


def values(
    age: int,
    current: int,
    potential: int,
    delta: int = 1,
    ages: Ages = (24, 22, 20, 18),
) -> tuple[int, int, int]:
    return forecast(age, current, potential, delta, ages)


def plan_of(
    players: tuple[Player, ...],
    delta: int = 1,
    ages: Ages | None = None,
) -> tuple[CaChange, ...]:
    return plan(rate(players, delta, ages or valid_ages()), delta)


class GrowthTests(unittest.TestCase):
    def test_uses_age_tiers_on_the_decimal_age(self) -> None:
        ages = (23, 21, 19, 17)

        self.assertEqual(values(169, 100, 100, ages=ages)[0], 70)
        self.assertEqual(values(170, 100, 100, ages=ages)[0], 80)
        self.assertEqual(values(189, 100, 100, ages=ages)[0], 80)
        self.assertEqual(values(190, 100, 100, ages=ages)[0], 90)
        self.assertEqual(values(209, 100, 100, ages=ages)[0], 90)
        self.assertEqual(values(210, 100, 100, ages=ages)[0], 100)
        self.assertEqual(values(229, 100, 100, ages=ages)[0], 100)
        self.assertEqual(forecast(230, 100, 100, 1, ages), (100, 100, 100))

    def test_expected_pa_caps_the_horizon_at_three_years(self) -> None:
        # 15 岁还剩 9 年，但只按 3 年算：60 + 36 = 96。
        self.assertEqual(values(150, 60, 240, ages=valid_ages())[1], 96)

    def test_expected_pa_uses_the_remaining_time_near_the_end(self) -> None:
        # 23.5 岁只剩 6 个月：140 + 6 = 146。
        self.assertEqual(values(235, 140, 180, ages=valid_ages())[1], 146)

    def test_expected_pa_never_exceeds_pa(self) -> None:
        self.assertEqual(values(170, 80, 90, ages=valid_ages())[1], 90)

    def test_forecast_returns_current_at_growth_age(self) -> None:
        ages = valid_ages()

        self.assertEqual(forecast(240, 120, 180, 1, ages), (120, 120, 120))
        self.assertEqual(forecast(241, 120, 180, 1, ages), (120, 120, 120))
        self.assertEqual(values(239, 100, 100, ages=ages)[0], 100)

    def test_expected_ca_adds_one_year_when_time_is_left(self) -> None:
        self.assertEqual(values(170, 80, 130, ages=valid_ages())[2], 91)

    def test_expected_ca_never_exceeds_the_ceiling(self) -> None:
        self.assertEqual(values(170, 50, 85, ages=valid_ages())[2], 59)

    def test_expected_ca_never_drops_below_current(self) -> None:
        self.assertEqual(values(170, 110, 84, ages=valid_ages())[2], 110)

    def test_expected_ca_uses_the_actual_months_under_one_year(self) -> None:
        ages = valid_ages()

        # 23.1 岁只剩 10 个月，23.5 岁只剩 6 个月。
        self.assertEqual(values(231, 100, 180, ages=ages)[2], 110)
        self.assertEqual(values(235, 100, 180, ages=ages)[2], 106)
        self.assertEqual(values(239, 100, 180, ages=ages)[2], 101)
        self.assertEqual(values(240, 100, 180, ages=ages)[2], 100)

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
                    (valid[0], valid[1], valid[2], bad),
                )

    def test_rejects_age_tiers_out_of_order(self) -> None:
        with self.assertRaises(ValueError):
            validate_boost(1, (17, 22, 20, 18))

    def test_rejects_an_age_tuple_of_the_wrong_length(self) -> None:
        with self.assertRaises(ValueError):
            validate_boost(1, (24, 22, 20))


class RateTests(unittest.TestCase):
    def test_fills_the_forecast_on_every_player(self) -> None:
        rated = rate((player(1, 170, 80, 180),), 1, valid_ages())

        self.assertEqual(rated[0].ceiling, 116)
        self.assertEqual(rated[0].expected_pa, 116)
        self.assertEqual(rated[0].expected_ca, 92)

    def test_keeps_the_player_order_and_fields(self) -> None:
        rated = rate(
            (player(1, 170, 80, 180), player(2, 200, 50, 100)),
            1,
            valid_ages(),
        )

        self.assertEqual([item.uid for item in rated], [1, 2])
        self.assertEqual(rated[1].current_ability, 50)
        self.assertEqual(rated[1].positions, ())


class PlanTests(unittest.TestCase):
    def test_plans_only_growth_below_the_ceiling(self) -> None:
        ages = (23, 21, 19, 17)
        players = (
            player(1, 170, 68, 100),
            player(2, 231, 100, 140),
            player(3, 230, 100, 100),
            player(4, 190, 50, 100),
        )

        changes = plan_of(players, 2, ages)

        self.assertEqual([change.uid for change in changes], [1, 4])
        self.assertEqual(changes[0].new_ca, 70)
        self.assertEqual(changes[1].new_ca, 52)

    def test_returns_nothing_when_everyone_is_at_the_ceiling(self) -> None:
        players = (
            player(1, 240, 100, 100),
            player(2, 250, 100, 100),
        )

        self.assertEqual(plan_of(players, 1), ())

    def test_never_lowers_ca_above_the_ceiling(self) -> None:
        players = (player(1, 180, 90, 100),)

        self.assertEqual(plan_of(players, 5), ())

    def test_caps_old_players_at_the_expected_pa(self) -> None:
        changes = plan_of((player(1, 235, 140, 180),), 1)

        self.assertEqual(changes[0].expected_pa, 146)
        self.assertEqual(changes[0].ceiling, 146)
        self.assertEqual(changes[0].new_ca, 141)
        self.assertEqual(changes[0].expected_ca, 146)

    def test_does_not_grow_at_growth_age(self) -> None:
        self.assertEqual(plan_of((player(1, 240, 140, 180),), 1), ())

    def test_young_players_keep_growing_toward_epa(self) -> None:
        changes = plan_of((player(1, 170, 80, 180),), 1)

        self.assertEqual(changes[0].expected_pa, 116)
        self.assertEqual(changes[0].ceiling, 116)
        self.assertEqual(changes[0].new_ca, 81)
        self.assertEqual(changes[0].expected_ca, 92)


if __name__ == "__main__":
    unittest.main()
