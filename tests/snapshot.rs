//! `/api/state` 快照和迁移前实现的对拍测试。

use std::fs;
use std::path::PathBuf;

use fm27_app::state::State;
use fm27_app::{Config, FmDate, Loan, Player, Report, Status};
use serde_json::Value;

fn loan(value: &Value) -> Option<Loan> {
    match value.as_str() {
        Some("in") => Some(Loan::In),
        Some("out") => Some(Loan::Out),
        None => None,
        Some(other) => panic!("unknown loan {other:?}"),
    }
}

fn player(value: &Value) -> Player {
    let uid = value["uid"].as_u64().expect("uid") as u32;
    let name = value["name"].as_str().expect("name").to_owned();
    let age_tenths = u16::try_from(value["age"].as_u64().expect("age")).expect("age fits u16");
    let current_ability =
        u16::try_from(value["current_ability"].as_u64().expect("ca")).expect("CA fits u16");
    let potential_ability =
        u16::try_from(value["potential_ability"].as_u64().expect("pa")).expect("PA fits u16");
    let positions = value["positions"]
        .as_array()
        .expect("positions")
        .iter()
        .map(|position| position.as_str().expect("position").to_owned())
        .collect::<Vec<_>>();
    Player {
        uid,
        name,
        address: value["address"].as_u64().expect("address"),
        kind: value["kind"].as_u64(),
        age_tenths,
        current_ability,
        potential_ability,
        positions,
        loan: loan(&value["loan"]),
        ceiling: 0,
        expected_pa: 0,
        expected_ca: 0,
    }
}

#[test]
fn snapshot_matches_golden_file() {
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golden.json"
    ))
    .expect("read golden fixture");
    let document: Value = serde_json::from_str(&text).expect("parse golden fixture");
    let scenarios = document["scenarios"].as_array().expect("scenarios");

    for scenario in scenarios {
        let name = scenario["name"].as_str().expect("name");
        let config = Config::from_json(&scenario["config"])
            .unwrap_or_else(|error| panic!("{name}: config: {error}"));
        let players: Vec<Player> = scenario["players"]
            .as_array()
            .expect("players")
            .iter()
            .map(player)
            .collect();
        let status = Status {
            date: Some(FmDate {
                year: 2026,
                month: 7,
                day: 6,
            }),
            loads: Some(1),
        };
        let report = Report::from_players(status, &players, &config);
        let mut state = State::new(config, PathBuf::from("fm27.json"));
        state.publish(&report);

        let actual = serde_json::to_value(state.snapshot()).expect("serialize snapshot");
        assert_eq!(actual, scenario["snapshot"], "{name}: snapshot");
    }
}
