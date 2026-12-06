from fm27.settings import (
    DEFAULT_FORMATION,
    CapRule,
    GrowthSettings,
    from_toml,
    growth_cap,
    growth_target,
    month_key,
    to_toml,
)


def settings() -> GrowthSettings:
    return GrowthSettings()


def test_cap_steps_by_age() -> None:
    cap = settings().cap
    assert growth_cap(17.0, 200, cap) == 140  # 200 × 0.7
    assert growth_cap(18.0, 200, cap) == 140
    assert growth_cap(18.1, 200, cap) == 160  # 200 × 0.8，不做插值
    assert growth_cap(20.0, 200, cap) == 160
    assert growth_cap(20.1, 200, cap) == 180  # 200 × 0.9
    assert growth_cap(22.0, 200, cap) == 180
    assert growth_cap(22.1, 200, cap) == 200  # 此后就是 PA 本身
    assert growth_cap(30.0, 150, cap) == 150


def test_cap_rounds_half_up() -> None:
    cap = CapRule(age70=0, age80=1, age90=2)
    assert growth_cap(0.0, 5, cap) == 4  # 3.5 向上取整


def test_only_players_who_can_grow_do() -> None:
    current = settings()
    assert growth_target(80, 150, 18.0, current) == 82
    assert growth_target(106, 150, 18.0, current) is None  # 18 岁的上限是 105，低于 CA 106
    assert growth_target(140, 150, 22.9, current) == 142  # 从 22.1 起上限就是 PA
    assert growth_target(150, 150, 20.0, current) is None  # 已达到 PA
    assert growth_target(100, -8, 18.0, current) is None  # PA 是范围
    assert growth_target(100, 150, 23.0, current) is None  # 达到 max_age
    assert growth_target(180, 150, 18.0, current) is None  # CA 高于 PA
    assert growth_target(0, 150, 18.0, current) is None
    assert growth_target(100, 201, 18.0, current) is None


def test_settings_are_validated() -> None:
    settings().validate()
    for change in (
        {"monthly_gain": 0},
        {"cap": CapRule(age70=18, age80=18, age90=22)},
        {"cap": CapRule(age70=18, age80=20, age90=18)},
        {"apa_shortfall_years": 0.0},
        {"aca_growth_years": float("nan")},
    ):
        try:
            settings().with_changes(**change).validate()
        except ValueError:
            continue
        raise AssertionError(f"{change} should not validate")


def test_settings_survive_toml_and_missing_fields_take_defaults() -> None:
    current = settings()
    text = to_toml(current)
    assert "formation" in text
    assert from_toml(text) == current

    parsed = from_toml("monthly_gain = 3")
    assert parsed.monthly_gain == 3
    assert parsed.max_age == GrowthSettings().max_age
    assert parsed.cap == CapRule()
    assert parsed.apa_shortfall_years == 2.0
    assert parsed.aca_growth_years == 0.5
    assert parsed.sell_age is None
    assert parsed.formation == DEFAULT_FORMATION


def test_the_sell_age_is_its_own_setting() -> None:
    current = settings()
    current.sell_age = 26
    assert from_toml(to_toml(current)) == current
    assert from_toml("sell_age = 25").sell_age == 25
    assert current.sell_age_or_default() == 26.0
    assert GrowthSettings().sell_age_or_default() == 21.0  # 旧的 max_age - apa_shortfall_years


def test_months_order_across_years() -> None:
    assert month_key(2026, 12) == month_key(2027, 1) - 1
    assert month_key(2026, 7) < month_key(2026, 8)
