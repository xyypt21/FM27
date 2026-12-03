use super::{Step, decide};

/// 2026 年 11 月，作为 `decide` 看到的月份编号。
const MONTH: i32 = 2026 * 12 + 11;

#[test]
fn a_same_month_does_nothing() {
    assert_eq!(decide((Some(3), Some(3)), Some(MONTH), Some(MONTH)), Step::Idle);
}

#[test]
fn the_first_month_is_remembered_without_writing() {
    assert_eq!(decide((Some(3), Some(3)), None, Some(MONTH)), Step::Remember);
}

#[test]
fn a_new_month_settles() {
    assert_eq!(decide((Some(3), Some(3)), Some(MONTH), Some(MONTH + 1)), Step::Settle);
}

#[test]
fn a_backward_month_without_a_load_does_nothing() {
    assert_eq!(decide((Some(3), Some(3)), Some(MONTH + 1), Some(MONTH)), Step::Idle);
}

#[test]
fn a_load_resets_the_month() {
    assert_eq!(decide((Some(3), Some(4)), Some(MONTH), Some(MONTH)), Step::Reset);
}

#[test]
fn a_load_beats_the_month() {
    assert_eq!(decide((Some(3), Some(4)), Some(MONTH), Some(MONTH + 1)), Step::Reset);
}

#[test]
fn an_unreadable_date_does_nothing() {
    assert_eq!(decide((Some(3), Some(3)), Some(MONTH), None), Step::Idle);
}

#[test]
fn an_unreadable_counter_falls_back_to_the_date() {
    assert_eq!(decide((None, None), Some(MONTH), Some(MONTH + 1)), Step::Settle);
}
