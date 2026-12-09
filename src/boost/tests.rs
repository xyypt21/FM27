use super::{AbilityAges, validate_boost};

fn valid_ages() -> AbilityAges {
    AbilityAges {
        growth_age: 24,
        ninety_age: 22,
        eighty_age: 20,
        seventy_age: 18,
    }
}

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
    assert!(validate_boost(1, valid_ages()).is_ok());
    assert!(validate_boost(200, valid_ages()).is_ok());
    assert!(validate_boost(0, valid_ages()).is_err());
    assert!(validate_boost(201, valid_ages()).is_err());
}

#[test]
fn accepts_ages_from_one_to_one_hundred() {
    let valid = valid_ages();
    for bad in [0, 101] {
        assert!(
            validate_boost(
                1,
                AbilityAges {
                    seventy_age: bad,
                    ..valid
                }
            )
            .is_err(),
            "{bad} is outside 1..=100"
        );
    }
}

#[test]
fn rejects_age_tiers_out_of_order() {
    let valid = valid_ages();
    assert!(validate_boost(1, valid).is_ok());
    assert!(
        validate_boost(
            1,
            AbilityAges {
                growth_age: 17,
                ..valid
            }
        )
        .is_err(),
        "growth below seventy"
    );
}
