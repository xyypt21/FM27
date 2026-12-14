//! 规则层的单元测试，逐项对应 Python 版本的测试。

use fm27_app::{
    Config, DEFAULT_AGES, DEFAULT_DELTA, DEFAULT_FORMATION, Formation, MonthError, Player, Status,
    build, buy, forecast, is_loaded, load_changed, month_step, plan, rate, sell, slots,
    validate_boost,
};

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

fn ages() -> (i32, i32, i32, i32) {
    DEFAULT_AGES
}

#[test]
fn status_rejects_invalid_dates() {
    assert!(Status::loaded(2024, 2, 29, None).is_some());
    assert!(Status::loaded(2026, 2, 29, None).is_none());
    assert!(Status::loaded(2026, 4, 31, None).is_none());
    assert!(Status::loaded(2026, 13, 1, None).is_none());
    assert!(Status::loaded(1900, 1, 1, None).is_none());
}

fn player(uid: u32, age: u16, ca: u16, pa: u16) -> Player {
    Player {
        uid,
        name: format!("Player {uid}"),
        address: 0,
        kind: Some(0),
        age_tenths: age,
        current_ability: ca,
        potential_ability: pa,
        positions: Vec::new(),
        loan: None,
        ceiling: 0,
        expected_pa: 0,
        expected_ca: 0,
    }
}

fn rated_player(uid: u32, ca: u16, positions: &[&str], age: u16, pa: u16) -> Player {
    let player = Player {
        uid,
        name: format!("Player {uid}"),
        address: 0,
        kind: Some(0),
        age_tenths: age,
        current_ability: ca,
        potential_ability: pa,
        positions: positions
            .iter()
            .map(|position| (*position).to_owned())
            .collect(),
        loan: None,
        ceiling: 0,
        expected_pa: 0,
        expected_ca: 0,
    };
    rate(&[player], 1, ages()).pop().expect("rated player")
}

fn rated(uid: u32, eca: u16, epa: u16, position: &str) -> Player {
    Player {
        uid,
        name: format!("Player {uid}"),
        address: 0,
        kind: Some(0),
        age_tenths: 200,
        current_ability: 100,
        potential_ability: 200,
        positions: vec![position.to_owned()],
        loan: None,
        ceiling: epa,
        expected_pa: epa,
        expected_ca: eca,
    }
}

fn custom_formation(pairs: &[(&str, i32)]) -> Formation {
    Formation::from_pairs(pairs.iter().copied()).expect("valid formation")
}

#[test]
fn validate_checks_age_and_ability_ranges() {
    assert!(player(1, 10, 1, 1).validate().is_ok());
    assert!(player(1, 1000, 200, 200).validate().is_ok());

    let age_low = player(1, 9, 100, 200).validate().unwrap_err();
    assert!(age_low.contains("age 0.9"));
    let age_high = player(1, 1001, 100, 200).validate().unwrap_err();
    assert!(age_high.contains("age 100.1"));

    let ca = player(1, 200, 0, 200).validate().unwrap_err();
    assert!(ca.contains("CA 0"));
    let pa = player(1, 200, 100, 201).validate().unwrap_err();
    assert!(pa.contains("PA 201"));
    let order = player(1, 200, 150, 100).validate().unwrap_err();
    assert!(order.contains("higher than PA 100"));
}

#[test]
fn growth_uses_age_tiers_on_the_decimal_age() {
    let ages = (23, 21, 19, 17);
    assert_eq!(forecast(169, 100, 100, 1, ages).0, 70);
    assert_eq!(forecast(170, 100, 100, 1, ages).0, 80);
    assert_eq!(forecast(189, 100, 100, 1, ages).0, 80);
    assert_eq!(forecast(190, 100, 100, 1, ages).0, 90);
    assert_eq!(forecast(209, 100, 100, 1, ages).0, 90);
    assert_eq!(forecast(210, 100, 100, 1, ages).0, 100);
    assert_eq!(forecast(229, 100, 100, 1, ages).0, 100);
    assert_eq!(forecast(230, 100, 100, 1, ages), (100, 100, 100));
}

#[test]
fn expected_pa_caps_the_horizon_at_three_years() {
    assert_eq!(forecast(150, 60, 240, 1, ages()).1, 96);
}

#[test]
fn expected_pa_uses_the_remaining_time_near_the_end() {
    assert_eq!(forecast(235, 140, 180, 1, ages()).1, 146);
}

#[test]
fn expected_pa_never_exceeds_pa() {
    assert_eq!(forecast(170, 80, 90, 1, ages()).1, 90);
}

#[test]
fn forecast_returns_current_at_growth_age() {
    assert_eq!(forecast(240, 120, 180, 1, ages()), (120, 120, 120));
    assert_eq!(forecast(241, 120, 180, 1, ages()), (120, 120, 120));
    assert_eq!(forecast(239, 100, 100, 1, ages()).0, 100);
}

#[test]
fn expected_ca_adds_one_year_when_time_is_left() {
    assert_eq!(forecast(170, 80, 130, 1, ages()).2, 91);
}

#[test]
fn expected_ca_never_exceeds_the_ceiling() {
    assert_eq!(forecast(170, 50, 85, 1, ages()).2, 59);
}

#[test]
fn expected_ca_never_drops_below_current() {
    assert_eq!(forecast(170, 110, 84, 1, ages()).2, 110);
}

#[test]
fn expected_ca_uses_the_actual_months_under_one_year() {
    assert_eq!(forecast(231, 100, 180, 1, ages()).2, 110);
    assert_eq!(forecast(235, 100, 180, 1, ages()).2, 106);
    assert_eq!(forecast(239, 100, 180, 1, ages()).2, 101);
    assert_eq!(forecast(240, 100, 180, 1, ages()).2, 100);
}

#[test]
fn rate_fills_the_forecast_on_every_player() {
    let rated = rate(&[player(1, 170, 80, 180)], 1, ages());
    assert_eq!(rated[0].ceiling, 116);
    assert_eq!(rated[0].expected_pa, 116);
    assert_eq!(rated[0].expected_ca, 92);
}

#[test]
fn rate_keeps_the_player_order_and_fields() {
    let rated = rate(
        &[player(1, 170, 80, 180), player(2, 200, 50, 100)],
        1,
        ages(),
    );
    assert_eq!(
        rated.iter().map(|item| item.uid).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(rated[1].current_ability, 50);
    assert!(rated[1].positions.is_empty());
}

#[test]
fn plan_only_grows_below_the_ceiling() {
    let ages = (23, 21, 19, 17);
    let players = [
        player(1, 170, 68, 100),
        player(2, 231, 100, 140),
        player(3, 230, 100, 100),
        player(4, 190, 50, 100),
    ];
    let changes = plan(&rate(&players, 2, ages), 2);
    assert_eq!(
        changes
            .iter()
            .map(|change| change.player.uid)
            .collect::<Vec<_>>(),
        [1, 4]
    );
    assert_eq!(changes[0].new_ca, 70);
    assert_eq!(changes[1].new_ca, 52);
}

#[test]
fn plan_returns_nothing_when_everyone_is_at_the_ceiling() {
    let players = [player(1, 240, 100, 100), player(2, 250, 100, 100)];
    assert!(plan(&rate(&players, 1, ages()), 1).is_empty());
}

#[test]
fn plan_never_lowers_ca_above_the_ceiling() {
    let players = [player(1, 180, 90, 100)];
    assert!(plan(&rate(&players, 5, ages()), 5).is_empty());
}

#[test]
fn plan_caps_old_players_at_the_expected_pa() {
    let players = [player(1, 235, 140, 180)];
    let changes = plan(&rate(&players, 1, ages()), 1);
    assert_eq!(changes[0].player.expected_pa, 146);
    assert_eq!(changes[0].player.ceiling, 146);
    assert_eq!(changes[0].new_ca, 141);
    assert_eq!(changes[0].player.expected_ca, 146);
}

#[test]
fn plan_does_not_grow_at_growth_age() {
    let players = [player(1, 240, 140, 180)];
    assert!(plan(&rate(&players, 1, ages()), 1).is_empty());
}

#[test]
fn plan_young_players_keep_growing_toward_epa() {
    let players = [player(1, 170, 80, 180)];
    let changes = plan(&rate(&players, 1, ages()), 1);
    assert_eq!(changes[0].player.expected_pa, 116);
    assert_eq!(changes[0].player.ceiling, 116);
    assert_eq!(changes[0].new_ca, 81);
    assert_eq!(changes[0].player.expected_ca, 92);
}

#[test]
fn default_formation_adds_up_to_eleven() {
    let total: u16 = DEFAULT_FORMATION.iter().map(|(_, count)| count).sum();
    assert_eq!(u32::from(total), u32::from(fm27_app::FORMATION_TOTAL));
}

#[test]
fn formation_rejects_a_wrong_total() {
    let error = Formation::from_pairs([("gk", 1), ("dc", 3)]).expect_err("wrong total");
    assert!(error.contains("add up to 11"));
}

#[test]
fn formation_rejects_an_unknown_position() {
    let error = Formation::from_pairs([("gk", 1), ("dc", 3), ("mc", 2), ("st", 5), ("xx", 0)])
        .expect_err("unknown position");
    assert!(error.contains("unknown"));
}

#[test]
fn formation_rejects_duplicates() {
    let error = Formation::from_pairs([("gk", 1), ("dc", 3), ("mc", 2), ("st", 5), ("st", 0)])
        .expect_err("duplicate");
    assert!(error.contains("duplicate"));
}

#[test]
fn formation_rejects_a_negative_count() {
    let error = Formation::from_pairs([("gk", 12), ("dc", -1)]).expect_err("negative");
    assert!(error.contains("negative"));
}

#[test]
fn goalkeeper_always_has_two_slots() {
    assert_eq!(slots("gk", 1), 2);
    assert_eq!(slots("gk", 3), 2);
    assert_eq!(slots("dc", 3), 8);
    assert_eq!(slots("mc", 2), 6);
}

#[test]
fn build_ranks_each_position_by_expected_ca() {
    let players = [
        rated_player(1, 100, &["dc"], 200, 200),
        rated_player(2, 110, &["dc", "dm"], 200, 200),
        rated_player(3, 90, &["gk"], 200, 200),
    ];
    let lines = build(&players, &DEFAULT_FORMATION);
    let dc: Vec<_> = lines.iter().filter(|line| line.position == "dc").collect();
    let gk: Vec<_> = lines.iter().filter(|line| line.position == "gk").collect();
    assert_eq!(
        dc.iter()
            .take(2)
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        ["Player 2", "Player 1"]
    );
    assert_eq!(
        dc.iter()
            .take(2)
            .map(|row| row.expected_ca)
            .collect::<Vec<_>>(),
        [122, 112]
    );
    assert_eq!(
        dc.iter()
            .take(2)
            .map(|row| row.expected_pa)
            .collect::<Vec<_>>(),
        [146, 136]
    );
    assert_eq!(dc.len(), 2);
    assert_eq!(gk[0].name, "Player 3");
}

#[test]
fn build_breaks_eca_ties_by_expected_pa() {
    let players = [
        rated_player(1, 110, &["dc"], 230, 200),
        rated_player(2, 110, &["dc"], 200, 200),
    ];
    let lines = build(&players, &DEFAULT_FORMATION);
    let dc: Vec<_> = lines.iter().filter(|line| line.position == "dc").collect();
    assert_eq!(
        dc.iter()
            .take(2)
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        ["Player 2", "Player 1"]
    );
    assert_eq!(
        dc.iter()
            .take(2)
            .map(|row| row.expected_ca)
            .collect::<Vec<_>>(),
        [122, 122]
    );
    assert_eq!(
        dc.iter()
            .take(2)
            .map(|row| row.expected_pa)
            .collect::<Vec<_>>(),
        [146, 122]
    );
}

#[test]
fn a_player_can_appear_in_several_positions() {
    let players = [rated_player(1, 110, &["dc", "dm"], 200, 200)];
    let pairs: Vec<(&str, i32)> = DEFAULT_FORMATION
        .iter()
        .map(|(position, count)| {
            let count = match position {
                "dm" | "mc" => 1,
                _ => i32::from(count),
            };
            (position, count)
        })
        .collect();
    let formation = Formation::from_pairs(pairs).expect("formation");
    let lines = build(&players, &formation);
    let dc = lines.iter().find(|line| line.position == "dc").expect("dc");
    let dm = lines.iter().find(|line| line.position == "dm").expect("dm");
    assert_eq!(dc.name, dm.name);
    assert_eq!(dc.expected_ca, dm.expected_ca);
}

#[test]
fn build_leaves_out_players_loaned_to_another_club() {
    let mut loan_in = rated_player(3, 140, &["dc"], 200, 200);
    loan_in.loan = Some("in");
    let mut loan_out = rated_player(2, 130, &["dc"], 200, 200);
    loan_out.loan = Some("out");
    let players = [rated_player(1, 120, &["dc"], 200, 200), loan_out, loan_in];
    let dc: Vec<_> = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .filter(|line| line.position == "dc")
        .map(|line| line.name.to_owned())
        .collect();
    assert_eq!(dc, ["Player 3", "Player 1"]);
}

#[test]
fn build_old_players_keep_their_current_ability() {
    let players = [rated_player(1, 140, &["st"], 250, 200)];
    let st = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .find(|line| line.position == "st")
        .expect("st");
    assert_eq!(st.expected_ca, 140);
    assert_eq!(st.expected_pa, 140);
}

#[test]
fn build_reserves_the_last_slot_for_the_best_epa_wildcard() {
    let players = [
        rated(1, 130, 140, "mc"),
        rated(2, 125, 150, "mc"),
        rated(3, 120, 160, "mc"),
        rated(4, 115, 170, "mc"),
        rated(5, 110, 180, "mc"),
        rated(6, 105, 300, "mc"),
        rated(7, 100, 200, "mc"),
    ];
    let mc: Vec<_> = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .filter(|line| line.position == "mc")
        .map(|line| line.name.to_owned())
        .collect();
    assert_eq!(
        mc,
        [
            "Player 1", "Player 2", "Player 3", "Player 4", "Player 5", "Player 6"
        ]
    );
    assert_eq!(mc.len(), 6);
}

#[test]
fn build_epa_wildcard_does_not_repeat_an_eca_pick() {
    let players = [
        rated(1, 130, 300, "mc"),
        rated(2, 125, 200, "mc"),
        rated(3, 120, 190, "mc"),
        rated(4, 115, 180, "mc"),
        rated(5, 110, 170, "mc"),
        rated(6, 100, 160, "mc"),
    ];
    let mc: Vec<_> = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .filter(|line| line.position == "mc")
        .map(|line| line.name.to_owned())
        .collect();
    assert_eq!(
        mc,
        (1..=6)
            .map(|uid| format!("Player {uid}"))
            .collect::<Vec<_>>()
    );
}

#[test]
fn build_returns_only_filled_slots() {
    let players = [rated_player(1, 100, &["dc"], 200, 200)];
    let dc: Vec<_> = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .filter(|line| line.position == "dc")
        .collect();
    assert_eq!(dc.len(), 1);
    assert_eq!(dc[0].slot, 1);
}

#[test]
fn build_skips_positions_with_no_players_in_the_formation() {
    let players = [rated_player(1, 100, &["dc", "dm"], 200, 200)];
    let positions: std::collections::HashSet<_> = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .map(|line| line.position.to_owned())
        .collect();
    assert_eq!(
        positions,
        std::collections::HashSet::from(["dc".to_owned()])
    );
}

#[test]
fn build_returns_display_fields() {
    let players = [rated_player(7, 110, &["dc"], 200, 200)];
    let entry = build(&players, &DEFAULT_FORMATION)
        .into_iter()
        .find(|line| line.position == "dc")
        .expect("dc");
    assert_eq!(entry.position, "dc");
    assert_eq!(entry.slot, 1);
    assert_eq!(entry.name, "Player 7");
    assert_eq!(entry.age, "20.0");
    assert_eq!(entry.expected_ca, 122);
    assert_eq!(entry.expected_pa, 146);
    assert_eq!(entry.uid, 7);
}

fn lineup_row(position: &str, slot: u16, eca: u16, epa: u16) -> fm27_app::LineupRow {
    fm27_app::LineupRow {
        position: position.to_owned(),
        slot,
        uid: 0,
        name: format!("{position} {slot}"),
        age: "20.0".to_owned(),
        expected_ca: eca,
        expected_pa: epa,
    }
}

#[test]
fn buy_ranks_positions_by_their_deficit_below_the_threshold() {
    let rows = [
        lineup_row("dc", 1, 200, 100),
        lineup_row("dc", 2, 200, 105),
        lineup_row("st", 1, 200, 101),
        lineup_row("st", 2, 200, 106),
        lineup_row("gk", 1, 200, 102),
        lineup_row("gk", 2, 200, 107),
        lineup_row("mc", 1, 200, 103),
        lineup_row("mc", 2, 200, 108),
        lineup_row("aml", 1, 200, 104),
        lineup_row("aml", 2, 200, 109),
    ];
    let (threshold, ranked) = buy(&rows);
    assert_eq!(threshold, Some(102));
    assert_eq!(
        ranked,
        [
            fm27_app::BuyRow {
                position: "dc".to_owned(),
                score: 2,
            },
            fm27_app::BuyRow {
                position: "st".to_owned(),
                score: 1,
            },
        ]
    );
}

#[test]
fn buy_returns_nothing_without_lineup_rows() {
    assert_eq!(buy(&[]), (None, Vec::new()));
}

#[test]
fn buy_leaves_out_rows_at_the_threshold() {
    let rows = [
        lineup_row("dc", 1, 200, 100),
        lineup_row("dc", 2, 200, 101),
        lineup_row("st", 1, 200, 101),
        lineup_row("st", 2, 200, 102),
        lineup_row("gk", 1, 200, 102),
        lineup_row("gk", 2, 200, 103),
        lineup_row("mc", 1, 200, 103),
        lineup_row("mc", 2, 200, 104),
        lineup_row("aml", 1, 200, 104),
        lineup_row("aml", 2, 200, 105),
    ];
    let (threshold, ranked) = buy(&rows);
    assert_eq!(threshold, Some(101));
    assert_eq!(
        ranked,
        [fm27_app::BuyRow {
            position: "dc".to_owned(),
            score: 1,
        }]
    );
}

fn sell_rows() -> Vec<fm27_app::LineupRow> {
    (1..=10)
        .map(|slot| fm27_app::LineupRow {
            position: "dc".to_owned(),
            slot,
            uid: 100 + u32::from(slot),
            name: format!("dc {slot}"),
            age: "20.0".to_owned(),
            expected_ca: 200,
            expected_pa: 100 + slot,
        })
        .collect()
}

#[test]
fn sell_lists_old_players_outside_the_lineup() {
    let players = [
        rated_player(1, 100, &["dc"], 240, 200),
        rated_player(2, 50, &["dc"], 220, 200),
        rated_player(3, 100, &["dc"], 220, 200),
        rated_player(104, 100, &["dc"], 240, 200),
        rated_player(5, 100, &["dc"], 180, 200),
    ];
    let rows = sell_rows();
    let threshold = buy(&rows).0;
    let sells = sell(&players, &rows, ages(), threshold);
    assert_eq!(sells.len(), 2);
    assert_eq!(sells[0].name, "Player 1");
    assert_eq!(sells[0].age, "24.0");
    assert_eq!(sells[0].positions, ["dc"]);
    assert_eq!(sells[0].expected_ca, 100);
    assert_eq!(sells[0].expected_pa, 100);
    assert_eq!(sells[1].name, "Player 2");
    assert_eq!(sells[1].age, "22.0");
    assert_eq!(sells[1].expected_ca, 62);
    assert_eq!(sells[1].expected_pa, 74);
}

#[test]
fn sell_ignores_players_already_in_the_lineup() {
    let players = [rated_player(101, 100, &["dc"], 240, 200)];
    let rows = sell_rows();
    let threshold = buy(&rows).0;
    assert!(sell(&players, &rows, ages(), threshold).is_empty());
}

#[test]
fn sell_ignores_players_loaned_to_another_club() {
    let mut player = rated_player(1, 100, &["dc"], 240, 200);
    player.loan = Some("out");
    let rows = sell_rows();
    let threshold = buy(&rows).0;
    assert!(sell(&[player], &rows, ages(), threshold).is_empty());
}

#[test]
fn sell_needs_a_buy_threshold_for_the_ninety_age_rule() {
    let players = [rated_player(2, 100, &["dc"], 220, 200)];
    assert!(sell(&players, &[], ages(), None).is_empty());
}

#[test]
fn status_requires_a_date_and_a_load_count() {
    assert!(is_loaded(&status(Some("2026-07-13"), Some(3))));
    assert!(!is_loaded(&status(None, Some(3))));
    assert!(!is_loaded(&status(Some("2026-07-13"), None)));
}

#[test]
fn status_measures_the_month_gap() {
    let previous = status(Some("2026-07-13"), Some(3));
    assert_eq!(
        month_step(&previous, &status(Some("2026-08-13"), Some(3))),
        Ok(1)
    );
    assert_eq!(
        month_step(
            &status(Some("2026-12-03"), Some(3)),
            &status(Some("2027-01-03"), Some(3))
        ),
        Ok(1)
    );
    assert_eq!(month_step(&previous, &previous), Ok(0));
}

#[test]
fn status_rejects_a_status_that_is_not_loaded() {
    assert_eq!(
        month_step(&status(None, Some(3)), &status(Some("2026-08-13"), Some(3))),
        Err(MonthError::NotLoaded)
    );
    assert_eq!(
        month_step(
            &status(Some("2026-07-13"), Some(3)),
            &status(Some("2026-08-13"), None)
        ),
        Err(MonthError::NotLoaded)
    );
}

#[test]
fn status_detects_a_changed_save_counter() {
    let previous = status(Some("2026-07-13"), Some(7));
    assert!(load_changed(
        &previous,
        &status(Some("2026-07-13"), Some(8))
    ));
    assert!(load_changed(
        &previous,
        &status(Some("2026-07-13"), Some(1))
    ));
    assert!(!load_changed(
        &previous,
        &status(Some("2026-07-13"), Some(7))
    ));
    assert!(!load_changed(&previous, &status(Some("2026-07-13"), None)));
    assert!(!load_changed(&status(Some("2026-07-13"), None), &previous));
}

#[test]
fn status_a_month_jump_is_an_error() {
    assert!(matches!(
        month_step(
            &status(Some("2026-07-13"), Some(3)),
            &status(Some("2026-09-13"), Some(3))
        ),
        Err(MonthError::Jump { .. })
    ));
}

#[test]
fn status_a_backwards_date_is_an_error() {
    assert!(matches!(
        month_step(
            &status(Some("2026-09-13"), Some(3)),
            &status(Some("2026-07-13"), Some(3))
        ),
        Err(MonthError::Back { .. })
    ));
}

#[test]
fn config_missing_file_uses_defaults() {
    let path = std::env::temp_dir().join(format!("fm27-missing-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let config = Config::load(&path);
    assert_eq!(config, Config::default());
    assert_eq!(config.delta(), DEFAULT_DELTA);
    assert_eq!(config.ages(), DEFAULT_AGES);
    assert_eq!(config.formation(), &DEFAULT_FORMATION);
}

#[test]
fn config_missing_formation_uses_defaults() {
    let config = Config::from_json_str(
        r#"{"delta":1,"growth_age":24,"ninety_age":22,"eighty_age":20,"seventy_age":18}"#,
    )
    .expect("config");
    assert_eq!(config.formation(), &DEFAULT_FORMATION);
}

#[test]
fn config_rejects_a_formation_that_does_not_add_up_to_eleven() {
    assert!(
        Config::from_json_str(
            r#"{"delta":1,"growth_age":24,"ninety_age":22,"eighty_age":20,"seventy_age":18,
               "formation":{"gk":1,"dc":3}}"#
        )
        .is_err()
    );
}

#[test]
fn config_accepts_a_partial_formation() {
    let config = Config::from_json_str(
        r#"{"delta":1,"growth_age":24,"ninety_age":22,"eighty_age":20,"seventy_age":18,
           "formation":{"GK":1,"DC":3,"MC":2,"ST":5}}"#,
    )
    .expect("config");
    assert_eq!(
        config
            .formation()
            .iter()
            .filter(|(_, count)| *count > 0)
            .collect::<Vec<_>>(),
        [("gk", 1), ("dc", 3), ("mc", 2), ("st", 5)]
    );
}

#[test]
fn config_save_and_load_round_trip() {
    let config = Config::new(
        2,
        (23, 21, 19, 17),
        custom_formation(&[("gk", 1), ("dc", 3), ("mc", 2), ("st", 5)]),
    )
    .expect("config");
    let path = std::env::temp_dir().join(format!("fm27-roundtrip-{}.json", std::process::id()));
    config.save(&path).expect("save");
    assert_eq!(Config::load(&path), config);
    let text = std::fs::read_to_string(&path).expect("read");
    let saved: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(saved["delta"], 2);
    assert_eq!(saved["growth_age"], 23);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn config_invalid_file_uses_defaults() {
    let path = std::env::temp_dir().join(format!("fm27-invalid-{}.json", std::process::id()));
    std::fs::write(&path, r#"{"delta": 2}"#).expect("write");
    assert_eq!(Config::load(&path), Config::default());
    std::fs::write(&path, "[]").expect("write");
    assert_eq!(Config::load(&path), Config::default());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn config_rejects_invalid_ages() {
    assert!(Config::new(1, (20, 22, 21, 18), DEFAULT_FORMATION).is_err());
}

#[test]
fn validate_boost_accepts_delta_from_one_to_two_hundred() {
    validate_boost(1, DEFAULT_AGES).expect("1");
    validate_boost(200, DEFAULT_AGES).expect("200");
    assert!(validate_boost(0, DEFAULT_AGES).is_err());
    assert!(validate_boost(201, DEFAULT_AGES).is_err());
}

#[test]
fn validate_boost_accepts_ages_from_one_to_one_hundred() {
    let (growth_age, ninety_age, eighty_age, _) = DEFAULT_AGES;
    for bad in [0, 101] {
        assert!(
            validate_boost(1, (growth_age, ninety_age, eighty_age, bad)).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn validate_boost_rejects_age_tiers_out_of_order() {
    assert!(validate_boost(1, (17, 22, 20, 18)).is_err());
}
