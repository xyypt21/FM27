use fm27_read::AbilityAges;

use super::{Observation, advance};
use crate::config::Config;

fn observation(year: u16, month: u8, loads: Option<u64>) -> Observation {
    Observation { year, month, loads }
}

fn config() -> Config {
    Config {
        delta: 1,
        ages: AbilityAges {
            growth_age: 24,
            ninety_age: 22,
            eighty_age: 20,
            seventy_age: 18,
        },
        preview: false,
    }
}

#[test]
fn labels_the_month() {
    assert_eq!(observation(2026, 7, None).label(), "2026-07");
    assert_eq!(observation(2027, 1, None).label(), "2027-01");
}

#[test]
fn measures_the_month_gap() {
    let previous = observation(2026, 7, Some(3));
    assert_eq!(observation(2026, 8, Some(3)).months_since(previous), 1);
    assert_eq!(
        observation(2027, 1, Some(3)).months_since(observation(2026, 12, None)),
        1
    );
    assert_eq!(observation(2026, 9, Some(3)).months_since(previous), 2);
    assert_eq!(observation(2026, 6, Some(3)).months_since(previous), -1);
}

#[test]
fn detects_a_changed_save_counter() {
    let previous = observation(2026, 7, Some(7));
    assert!(observation(2026, 7, Some(8)).load_changed(previous));
    assert!(observation(2026, 7, Some(1)).load_changed(previous));
    assert!(!observation(2026, 7, Some(7)).load_changed(previous));
    assert!(!observation(2026, 7, None).load_changed(previous));
    assert!(!observation(2026, 7, Some(7)).load_changed(observation(2026, 7, None)));
}

#[test]
fn an_unchanged_month_keeps_the_baseline() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 7, Some(3));
    assert_eq!(advance(previous, current, &config()), Ok(Some(current)));
}

#[test]
fn a_save_load_resets_before_the_month_comparison() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 9, Some(4));
    assert_eq!(advance(previous, current, &config()), Ok(Some(current)));
}

#[test]
fn a_month_jump_is_an_error() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 9, Some(3));
    assert!(advance(previous, current, &config()).is_err());
}

#[test]
fn a_backwards_date_is_an_error() {
    let previous = observation(2026, 9, Some(3));
    let current = observation(2026, 7, Some(3));
    assert!(advance(previous, current, &config()).is_err());
}
