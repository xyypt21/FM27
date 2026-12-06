from fm27.date import Ymd, age_tenths_on


def test_age_carries_tenths_and_handles_leap_days() -> None:
    today = Ymd(2026, 7, 18)

    def age(birth: Ymd) -> float | None:
        return age_tenths_on(birth, today)

    assert abs(age(Ymd(2000, 7, 21)) - 25.9) < 0.05  # 离 26 岁还差三天
    assert abs(age(Ymd(2000, 7, 18)) - 26.0) < 0.05
    assert age(Ymd(2027, 1, 1)) is None

    # 2 月 29 日出生的人，在平年按 2 月 28 日过生日。
    leap = Ymd(2000, 2, 29)
    assert abs(age_tenths_on(leap, Ymd(2025, 2, 28)) - 24.9) < 0.05
    assert abs(age_tenths_on(leap, Ymd(2025, 3, 1)) - 25.0) < 0.05

    # 日历上不存在的日期。
    assert age_tenths_on(Ymd(2025, 2, 30), today) is None
