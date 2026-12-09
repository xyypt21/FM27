use super::AbilityAges;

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
