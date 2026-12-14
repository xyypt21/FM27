//! 不需要游戏的测试。
//!
//! 覆盖 `human.rs` 的重复检测、`ability.rs` 的年龄计算和能力校验，以及
//! `players.rs` 的位置映射。真正读取游戏和写回 CA 仍需要 FM27 正在运行。

use fmlibre_core::FmDate;

use crate::Player;
use crate::ability::age_in_tenths;
use crate::human::validate_unique;
use crate::players::playable_positions;

fn date(year: u16, month: u8, day: u8) -> FmDate {
    FmDate { year, month, day }
}

#[test]
fn lists_playable_positions_best_first() {
    let mut ratings = [0u8; 15];
    ratings[3] = 17; // dc
    ratings[5] = 20; // dm
    ratings[7] = 20; // mc
    ratings[12] = 14; // st, below the playable rating
    assert_eq!(playable_positions(&ratings), vec!["dm", "mc", "dc"]);
}

#[test]
fn rejects_an_empty_list() {
    assert_eq!(validate_unique(&[]), Err("the list is empty".to_owned()));
}

#[test]
fn describes_a_repeated_value_in_hexadecimal() {
    assert_eq!(
        validate_unique(&[0x10, 0x20, 0x10]),
        Err("0x10 appears more than once".to_owned())
    );
}

#[test]
fn accepts_unique_values() {
    assert_eq!(validate_unique(&[1, 2, 3]), Ok(()));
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
    let valid = |ca: u16, pa: u16| {
        Player {
            uid: 1,
            name: "Player".to_owned(),
            address: 0,
            kind: Some(0),
            age_tenths: 200,
            current_ability: ca,
            potential_ability: pa,
            positions: Vec::new(),
            loan: None,
            ceiling: 0,
            expected_pa: 0,
            expected_ca: 0,
        }
        .validate()
        .is_ok()
    };
    assert!(valid(1, 1));
    assert!(valid(100, 100));
    assert!(valid(200, 200));
    assert!(!valid(0, 200));
    assert!(!valid(201, 200));
    assert!(!valid(100, 0));
    assert!(!valid(100, 201));
    // CA 不能高于 PA。
    assert!(!valid(150, 100));
}
