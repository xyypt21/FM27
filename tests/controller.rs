//! 月份状态机测试：等待、基线、换档、换月和异常重置。
//!
//! 这些测试不需要游戏，只构造 [`fm27_app::Status`] 并检查 [`Action`]。

use fm27_app::Status;
use fm27_app::controller::{Action, Controller};

fn status(text: Option<&str>, loads: Option<i64>) -> Status {
    match text {
        Some(text) => {
            let parts: Vec<u16> = text
                .split('-')
                .map(|part| part.parse().expect("date part"))
                .collect();
            Status::loaded(
                parts[0],
                u8::try_from(parts[1]).expect("month fits u8"),
                u8::try_from(parts[2]).expect("day fits u8"),
                loads,
            )
            .expect("valid date")
        }
        None => Status::unloaded(loads),
    }
}

fn check(controller: &mut Controller, status: &Status) -> Action {
    controller.check(status)
}

#[test]
fn waits_once_for_a_loaded_save() {
    let mut controller = Controller::new();
    let unloaded = status(None, None);

    assert_eq!(check(&mut controller, &unloaded), Action::Wait);
    assert_eq!(check(&mut controller, &unloaded), Action::StillWaiting);
    assert_eq!(controller.baseline(), None);
}

#[test]
fn starts_watching_on_the_first_loaded_status() {
    let mut controller = Controller::new();
    let loaded = status(Some("2026-07-06"), Some(1));

    assert_eq!(check(&mut controller, &loaded), Action::Start);
    assert_eq!(controller.baseline(), Some(&loaded));
}

#[test]
fn grows_when_the_month_advances() {
    let mut controller = Controller::new();
    let july = status(Some("2026-07-06"), Some(1));
    let august = status(Some("2026-08-06"), Some(1));

    assert_eq!(check(&mut controller, &july), Action::Start);
    assert_eq!(check(&mut controller, &august), Action::Grow);
}

#[test]
fn does_nothing_in_the_same_month() {
    let mut controller = Controller::new();
    let july = status(Some("2026-07-06"), Some(1));

    assert_eq!(check(&mut controller, &july), Action::Start);
    assert_eq!(check(&mut controller, &july), Action::Nothing);
}

#[test]
fn reloads_when_the_save_count_changes() {
    let mut controller = Controller::new();
    let first = status(Some("2026-07-06"), Some(1));
    let second = status(Some("2026-08-06"), Some(2));

    assert_eq!(check(&mut controller, &first), Action::Start);
    assert_eq!(check(&mut controller, &second), Action::Reload);
    assert_eq!(controller.baseline(), Some(&second));
}

#[test]
fn reloads_after_an_unloaded_period() {
    let mut controller = Controller::new();
    let first = status(Some("2026-07-06"), Some(1));
    let second = status(Some("2026-07-06"), Some(2));
    let unloaded = status(None, None);

    assert_eq!(check(&mut controller, &first), Action::Start);
    assert_eq!(check(&mut controller, &unloaded), Action::Wait);
    assert_eq!(check(&mut controller, &unloaded), Action::StillWaiting);
    assert_eq!(check(&mut controller, &second), Action::Reload);
}

#[test]
fn resets_the_baseline_when_the_month_jumps() {
    let mut controller = Controller::new();
    let july = status(Some("2026-07-06"), Some(1));
    let september = status(Some("2026-09-06"), Some(1));

    assert_eq!(check(&mut controller, &july), Action::Start);
    assert!(matches!(
        check(&mut controller, &september),
        Action::Reset(fm27_app::monitor::MonthError::Jump { .. })
    ));
    assert_eq!(controller.baseline(), None);
    assert_eq!(check(&mut controller, &september), Action::Start);
}

#[test]
fn resets_the_baseline_when_the_date_moves_back() {
    let mut controller = Controller::new();
    let july = status(Some("2026-07-06"), Some(1));
    let june = status(Some("2026-06-06"), Some(1));

    assert_eq!(check(&mut controller, &july), Action::Start);
    assert!(matches!(
        check(&mut controller, &june),
        Action::Reset(fm27_app::monitor::MonthError::Back { .. })
    ));
    assert_eq!(controller.baseline(), None);
}
