use super::age_in_tenths;
use crate::check_player;
use fmlibre_core::FmDate;

fn date(year: u16, month: u8, day: u8) -> FmDate {
    FmDate { year, month, day }
}

#[test]
fn counts_fractional_years_to_one_decimal() {
    let today = date(2026, 7, 13);
    assert_eq!(age_in_tenths(date(2003, 7, 13), today), 230);
    assert_eq!(age_in_tenths(date(2003, 1, 13), today), 234);
    // 差一天满 23 岁：364/365 截断后是 .9，不是 .0。
    assert_eq!(age_in_tenths(date(2003, 7, 14), today), 229);
}

#[test]
fn truncates_to_one_decimal() {
    let today = date(2026, 1, 2);
    // 一天是 1/365 年，约 0.003 年，保留一位后仍是 .0。
    assert_eq!(age_in_tenths(date(2000, 1, 1), today), 260);
    // 36 天约 0.098 年，仍是 .0。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 6)), 260);
    // 37 天约 0.101 年，截断后是 .1。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 7)), 261);
}

#[test]
fn uses_the_leap_year_length() {
    // 闰年年末：365/366 年，截断后是 .9。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2028, 12, 31)), 289);
}

#[test]
fn accepts_ages_from_one_to_one_hundred() {
    let today = date(2026, 7, 13);
    assert_eq!(
        check_player(age_in_tenths(date(2025, 7, 13), today), 100, 200),
        Ok(10)
    ); // 1.0
    assert!(check_player(age_in_tenths(date(2025, 7, 14), today), 100, 200).is_err()); // 0.9
    assert_eq!(
        check_player(age_in_tenths(date(1926, 7, 13), today), 100, 200),
        Ok(1000)
    ); // 100.0
    assert!(check_player(age_in_tenths(date(1925, 7, 12), today), 100, 200).is_err()); // 101.0
    assert!(check_player(age_in_tenths(date(2027, 1, 1), today), 100, 200).is_err()); // future
}

#[test]
fn accepts_abilities_from_one_to_two_hundred() {
    assert_eq!(check_player(230, 1, 1), Ok(230));
    assert_eq!(check_player(230, 100, 100), Ok(230));
    assert_eq!(check_player(230, 200, 200), Ok(230));
    assert!(check_player(230, 0, 200).is_err());
    assert!(check_player(230, 201, 200).is_err());
    assert!(check_player(230, 100, 0).is_err());
    assert!(check_player(230, 100, 201).is_err());
    // CA 不能高于 PA。
    assert!(check_player(230, 150, 100).is_err());
}
