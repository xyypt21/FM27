use super::*;

fn settings() -> GrowthSettings {
    GrowthSettings {
        monthly_gain: 2,
        max_age: 23,
        apa_shortfall_years: 2.0,
        aca_growth_years: 0.5,
        cap: CapRule { age70: 18, age80: 20, age90: 22 },
        sell_age: None,
        formation: DEFAULT_FORMATION.to_owned(),
    }
}

#[test]
fn cap_steps_by_age() {
    let cap = settings().cap;
    assert_eq!(growth_cap(17.0, 200, &cap), 140); // 200 × 0.7
    assert_eq!(growth_cap(18.0, 200, &cap), 140);
    assert_eq!(growth_cap(18.1, 200, &cap), 160); // 200 × 0.8，不做插值
    assert_eq!(growth_cap(20.0, 200, &cap), 160);
    assert_eq!(growth_cap(20.1, 200, &cap), 180); // 200 × 0.9
    assert_eq!(growth_cap(22.0, 200, &cap), 180);
    assert_eq!(growth_cap(22.1, 200, &cap), 200); // 此后就是 PA 本身
    assert_eq!(growth_cap(30.0, 150, &cap), 150);
}

#[test]
fn cap_rounds_half_up() {
    // 0.5 CA 不是真实值，但舍入规则是：向上取整，而不是取偶数。
    let cap = CapRule { age70: 0, age80: 1, age90: 2 };
    assert_eq!(growth_cap(0.0, 5, &cap), 4); // 3.5 向上取整
}

#[test]
fn only_players_who_can_grow_do() {
    let settings = settings();
    assert_eq!(growth_target(80, 150, 18.0, &settings), Some(82));
    assert_eq!(growth_target(106, 150, 18.0, &settings), None); // 18 岁的上限是 105，低于 CA 106
    assert_eq!(growth_target(140, 150, 22.9, &settings), Some(142)); // 从 22.1 起上限就是 PA
    assert_eq!(growth_target(150, 150, 20.0, &settings), None); // 已达到 PA
    assert_eq!(growth_target(100, -8, 18.0, &settings), None); // PA 是范围
    assert_eq!(growth_target(100, 150, 23.0, &settings), None); // 达到 max_age
    assert_eq!(growth_target(180, 150, 18.0, &settings), None); // CA 高于 PA
    assert_eq!(growth_target(0, 150, 18.0, &settings), None);
    assert_eq!(growth_target(100, 201, 18.0, &settings), None);
}

#[test]
fn settings_are_validated() {
    assert!(settings().validate().is_ok());
    let mut bad = settings();
    bad.monthly_gain = 0;
    assert!(bad.validate().is_err());
    let mut bad = settings();
    bad.cap.age80 = bad.cap.age70;
    assert!(bad.validate().is_err());
    let mut bad = settings();
    bad.cap.age90 = bad.cap.age70;
    assert!(bad.validate().is_err());
    let mut bad = settings();
    bad.apa_shortfall_years = 0.0;
    assert!(bad.validate().is_err());
    let mut bad = settings();
    bad.aca_growth_years = f32::NAN;
    assert!(bad.validate().is_err());
}

#[test]
fn settings_survive_json_and_missing_fields_take_defaults() {
    let settings = settings();
    let text = serde_json::to_string(&settings).unwrap();
    assert!(!text.contains("\"formation\"")); // 阵型只存在 formation.json
    assert_eq!(serde_json::from_str::<GrowthSettings>(&text).unwrap(), settings);

    // 旧设置文件里的阵型仍能读出来，用于一次性迁移。
    let legacy: GrowthSettings = serde_json::from_str(r#"{"formation": "GK 11"}"#).unwrap();
    assert_eq!(legacy.formation, "GK 11");

    let parsed: GrowthSettings = serde_json::from_str(r#"{"monthly_gain": 3}"#).unwrap();
    assert_eq!(parsed.monthly_gain, 3);
    assert_eq!(parsed.max_age, GrowthSettings::default().max_age);
    assert_eq!(parsed.cap, CapRule::default());
    assert_eq!(parsed.apa_shortfall_years, 2.0);
    assert_eq!(parsed.aca_growth_years, 0.5);
    assert_eq!(parsed.sell_age, None);
    assert_eq!(parsed.formation, DEFAULT_FORMATION);
}

#[test]
fn the_sell_age_is_its_own_setting() {
    let mut settings = settings();
    settings.sell_age = Some(26);
    let text = serde_json::to_string(&settings).unwrap();
    assert_eq!(serde_json::from_str::<GrowthSettings>(&text).unwrap(), settings);
    assert_eq!(serde_json::from_str::<GrowthSettings>(r#"{"sell_age": 25}"#).unwrap().sell_age, Some(25));
    assert_eq!(settings.sell_age(), 26.0);
    assert_eq!(GrowthSettings::default().sell_age(), 21.0); // 旧的 max_age - apa_shortfall_years
}

#[test]
fn a_cap_from_the_old_settings_takes_the_new_defaults() {
    let old = r#"{"cap": {"age1": 18, "ratio1": 0.7, "age2": 20, "ratio2": 0.8}}"#;
    let parsed: GrowthSettings = serde_json::from_str(old).unwrap();
    assert_eq!(parsed.cap, CapRule { age70: 18, age80: 20, age90: 22 });
}

#[test]
fn months_order_across_years() {
    assert_eq!(month_key(2026, 12), month_key(2027, 1) - 1);
    assert!(month_key(2026, 7) < month_key(2026, 8));
}
