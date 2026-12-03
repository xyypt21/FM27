use super::*;

#[test]
fn age_carries_tenths_and_handles_leap_days() {
    let today = Ymd::new(2026, 7, 18);
    let age = |birth: Ymd| age_tenths_on(birth, today);
    assert!((age(Ymd::new(2000, 7, 21)).unwrap() - 25.9).abs() < 0.05); // 离 26 岁还差三天
    assert!((age(Ymd::new(2000, 7, 18)).unwrap() - 26.0).abs() < 0.05);
    assert_eq!(age(Ymd::new(2027, 1, 1)), None);

    // 2 月 29 日出生的人，在平年按 2 月 28 日过生日。
    let leap = Ymd::new(2000, 2, 29);
    let age = age_tenths_on(leap, Ymd::new(2025, 2, 28)).unwrap();
    assert!((age - 24.9).abs() < 0.05, "{age}");
    let age = age_tenths_on(leap, Ymd::new(2025, 3, 1)).unwrap();
    assert!((age - 25.0).abs() < 0.05, "{age}");

    // 日历上不存在的日期。
    assert_eq!(age_tenths_on(Ymd::new(2025, 2, 30), today), None);
}
