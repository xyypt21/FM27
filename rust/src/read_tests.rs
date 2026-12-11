//! 读取与写入公共逻辑的测试，对应 `ability.rs`、`players.rs` 和 `human.rs`。

use fmlibre_core::FmDate;

use crate::ability::{age_in_tenths, validate_abilities};
use crate::human::duplicate;

fn date(year: u16, month: u8, day: u8) -> FmDate {
    FmDate { year, month, day }
}

#[test]
fn rejects_an_empty_list() {
    assert_eq!(duplicate(&[]), Err("the list is empty".to_owned()));
}

#[test]
fn describes_a_repeated_value_in_hexadecimal() {
    assert_eq!(
        duplicate(&[0x10, 0x20, 0x10]),
        Err("0x10 appears more than once".to_owned())
    );
}

#[test]
fn accepts_unique_values() {
    assert_eq!(duplicate(&[1, 2, 3]), Ok(()));
}

#[test]
fn counts_fractional_years_to_one_decimal() {
    let today = date(2026, 7, 13);
    assert_eq!(age_in_tenths(date(2003, 7, 13), today), Ok(230));
    assert_eq!(age_in_tenths(date(2003, 1, 13), today), Ok(234));
    // 差一天满 23 岁：364/365 截断后是 .9，不是 .0。
    assert_eq!(age_in_tenths(date(2003, 7, 14), today), Ok(229));
}

#[test]
fn truncates_to_one_decimal() {
    let today = date(2026, 1, 2);
    // 一天是 1/365 年，约 0.003 年，保留一位后仍是 .0。
    assert_eq!(age_in_tenths(date(2000, 1, 1), today), Ok(260));
    // 36 天约 0.098 年，仍是 .0。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 6)), Ok(260));
    // 37 天约 0.101 年，截断后是 .1。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 7)), Ok(261));
}

#[test]
fn uses_365_days_per_year() {
    // 2000-01-01 到 2028-12-31 按每年 365 天折算：28 年 + 365 天，正好多出 1.0 年。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2028, 12, 31)), Ok(290));
}

#[test]
fn accepts_ages_from_one_to_one_hundred() {
    let today = date(2026, 7, 13);
    assert_eq!(age_in_tenths(date(2025, 7, 13), today), Ok(10)); // 1.0
    assert!(age_in_tenths(date(2025, 7, 14), today).is_err()); // 0.9
    assert_eq!(age_in_tenths(date(1926, 7, 13), today), Ok(1000)); // 100.0
    assert!(age_in_tenths(date(1925, 7, 12), today).is_err()); // 101.0
    assert!(age_in_tenths(date(2027, 1, 1), today).is_err()); // future
}

#[test]
fn clamps_february_29_in_non_leap_years() {
    assert_eq!(age_in_tenths(date(2004, 2, 29), date(2026, 2, 28)), Ok(210));
    assert_eq!(age_in_tenths(date(2004, 2, 29), date(2028, 2, 29)), Ok(240));
}

#[test]
fn accepts_abilities_from_one_to_two_hundred() {
    assert!(validate_abilities(1, 1).is_ok());
    assert!(validate_abilities(100, 100).is_ok());
    assert!(validate_abilities(200, 200).is_ok());
    assert!(validate_abilities(0, 200).is_err());
    assert!(validate_abilities(201, 200).is_err());
    assert!(validate_abilities(100, 0).is_err());
    assert!(validate_abilities(100, 201).is_err());
    // CA 不能高于 PA。
    assert!(validate_abilities(150, 100).is_err());
}
