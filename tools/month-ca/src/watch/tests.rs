use super::{Month, Observation, Step, step};

fn observation(year: u16, month: u8, loads: Option<u64>) -> Observation {
    Observation {
        month: Month::of(year, month),
        loads,
    }
}

#[test]
fn labels_the_month() {
    assert_eq!(Month::of(2026, 7).label(), "2026-07");
    assert_eq!(Month::of(2027, 1).label(), "2027-01");
}

#[test]
fn advances_by_one_month() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 8, Some(3));
    assert_eq!(step(&previous, &current), Ok(Step::Boost));
}

#[test]
fn advances_across_the_year_boundary() {
    let previous = observation(2026, 12, Some(3));
    let current = observation(2027, 1, Some(3));
    assert_eq!(step(&previous, &current), Ok(Step::Boost));
}

#[test]
fn an_unreadable_save_counter_does_not_block_a_month() {
    let previous = observation(2026, 7, None);
    let current = observation(2026, 8, None);
    assert_eq!(step(&previous, &current), Ok(Step::Boost));
}

#[test]
fn a_save_load_resets_before_the_month_comparison() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 9, Some(4));
    assert_eq!(step(&previous, &current), Ok(Step::SaveLoaded));
}

#[test]
fn a_reset_save_counter_also_counts_as_a_load() {
    let previous = observation(2026, 7, Some(7));
    let current = observation(2026, 9, Some(1));
    assert_eq!(step(&previous, &current), Ok(Step::SaveLoaded));
}

#[test]
fn a_month_jump_is_an_error() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 9, Some(3));
    assert!(step(&previous, &current).is_err());
}

#[test]
fn a_backwards_date_is_an_error() {
    let previous = observation(2026, 9, Some(3));
    let current = observation(2026, 7, Some(3));
    assert!(step(&previous, &current).is_err());
}

#[test]
fn an_unchanged_month_does_nothing() {
    let previous = observation(2026, 7, Some(3));
    let current = observation(2026, 7, Some(3));
    assert_eq!(step(&previous, &current), Ok(Step::SameMonth));
}
