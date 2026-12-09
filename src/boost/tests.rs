use super::{AbilityAges, validate_delta};

#[test]
fn uses_age_tiers_on_the_decimal_age() {
    let ages = AbilityAges {
        growth_age: 23,
        ninety_age: 21,
        eighty_age: 19,
        seventy_age: 17,
    };
    assert_eq!(ages.ceiling(170, 100), Some(70));
    assert_eq!(ages.ceiling(171, 100), Some(80));
    assert_eq!(ages.ceiling(190, 100), Some(80));
    assert_eq!(ages.ceiling(191, 100), Some(90));
    assert_eq!(ages.ceiling(210, 100), Some(90));
    assert_eq!(ages.ceiling(211, 100), Some(100));
    assert_eq!(ages.ceiling(230, 100), Some(100));
    assert_eq!(ages.ceiling(231, 100), None);
}

#[test]
fn accepts_delta_from_one_to_two_hundred() {
    assert!(validate_delta(1).is_ok());
    assert!(validate_delta(200).is_ok());
    assert!(validate_delta(0).is_err());
    assert!(validate_delta(201).is_err());
}

#[test]
fn accepts_ages_from_one_to_one_hundred() {
    let valid = AbilityAges {
        growth_age: 24,
        ninety_age: 22,
        eighty_age: 20,
        seventy_age: 18,
    };
    assert!(valid.validate().is_ok());
    for bad in [0, 101] {
        assert!(
            AbilityAges {
                seventy_age: bad,
                ..valid
            }
            .validate()
            .is_err(),
            "{bad} is outside 1..=100"
        );
    }
    assert!(
        AbilityAges {
            growth_age: 17,
            ..valid
        }
        .validate()
        .is_err(),
        "growth below seventy"
    );
}
