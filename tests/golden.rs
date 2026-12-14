//! 和迁移前实现对拍的 golden 测试。
//!
//! `tests/fixtures/golden.json` 保存迁移前实现跑固定输入得到的结果。这里读取同一份
//! 文件，逐字段比较 Rust 的输出。

use std::fs;

use fm27_app::{Config, Loan, Player, build, buy, plan, rate, sell};
use serde_json::{Value, json};

fn loan(value: &Value) -> Option<Loan> {
    match value.as_str() {
        Some("in") => Some(Loan::In),
        Some("out") => Some(Loan::Out),
        None => None,
        Some(other) => panic!("unknown loan {other:?}"),
    }
}

fn loan_json(loan: Option<Loan>) -> Option<&'static str> {
    match loan {
        Some(Loan::In) => Some("in"),
        Some(Loan::Out) => Some("out"),
        None => None,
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

fn player_json(player: &Player) -> Value {
    json!({
        "uid": player.uid,
        "name": player.name,
        "address": player.address,
        "kind": player.kind,
        "age": player.age_tenths,
        "current_ability": player.current_ability,
        "potential_ability": player.potential_ability,
        "positions": player.positions,
        "loan": loan_json(player.loan),
        "ceiling": player.ceiling,
        "expected_pa": player.expected_pa,
        "expected_ca": player.expected_ca,
    })
}

#[test]
fn matches_golden_file() {
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/golden.json"
    ))
    .expect("read golden fixture");
    let document: Value = serde_json::from_str(&text).expect("parse golden fixture");
    let scenarios = document["scenarios"].as_array().expect("scenarios");
    assert!(!scenarios.is_empty());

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
        let rated = rate(&players, config.delta(), config.ages());

        let expected_players = scenario["players"].as_array().expect("players");
        assert_eq!(
            Value::Array(rated.iter().map(player_json).collect()),
            Value::Array(expected_players.clone()),
            "{name}: rate"
        );

        let changes: Vec<Value> = plan(&rated, config.delta())
            .into_iter()
            .map(|change| json!({"uid": change.player.uid, "new_ca": change.new_ca}))
            .collect();
        assert_eq!(Value::Array(changes), scenario["plan"], "{name}: plan");

        let rows = build(&rated, config.formation());
        let rows_json: Vec<Value> = rows
            .iter()
            .map(|row| {
                json!({
                    "position": row.position,
                    "slot": row.slot,
                    "uid": row.uid,
                    "name": row.name,
                    "age": row.age,
                    "expected_ca": row.expected_ca,
                    "expected_pa": row.expected_pa,
                })
            })
            .collect();
        assert_eq!(
            Value::Array(rows_json),
            scenario["lineup"],
            "{name}: lineup"
        );

        let (threshold, buys) = buy(&rows);
        let buys_json: Vec<Value> = buys
            .iter()
            .map(|row| json!({"position": row.position, "score": row.score}))
            .collect();
        assert_eq!(
            json!({"threshold": threshold, "rows": buys_json}),
            scenario["buy"],
            "{name}: buy"
        );

        let sells = sell(&rated, &rows, config.ages(), threshold);
        let sells_json: Vec<Value> = sells
            .iter()
            .map(|row| {
                json!({
                    "name": row.name,
                    "age": row.age,
                    "positions": row.positions,
                    "expected_ca": row.expected_ca,
                    "expected_pa": row.expected_pa,
                })
            })
            .collect();
        assert_eq!(Value::Array(sells_json), scenario["sell"], "{name}: sell");
    }
}
