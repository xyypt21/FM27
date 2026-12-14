//! 不需要游戏的测试。
//!
//! 覆盖 `protocol.rs` 的错误响应编码、`human.rs` 的重复检测，以及 `ability.rs` 的
//! 年龄计算和能力校验。真正读取游戏和写回 CA 仍需要 FM27 正在运行。

use fmlibre_core::FmDate;
use serde_json::json;

use crate::ability::{age_in_tenths, validate_abilities};
use crate::human::validate_unique;
use crate::players::{Player, playable_positions};
use crate::protocol::{CaChange, Command, failure};

fn parse_command(request: serde_json::Value) -> Command {
    serde_json::from_value(request).expect("request should parse")
}

fn player() -> Player {
    Player {
        name: "A B".to_owned(),
        uid: 1,
        address: 4096,
        kind: Some(0),
        age: 245,
        current_ability: 100,
        potential_ability: 120,
        positions: Vec::new(),
        loan: None,
    }
}

fn date(year: u16, month: u8, day: u8) -> FmDate {
    FmDate { year, month, day }
}

#[test]
fn parses_every_command() {
    assert_eq!(parse_command(json!({ "cmd": "status" })), Command::Status);
    assert_eq!(parse_command(json!({ "cmd": "players" })), Command::Players);
}

#[test]
fn parses_ca_changes() {
    let command = parse_command(json!({
        "cmd": "write_ca",
        "changes": [
            {
                "player": {
                    "uid": 1,
                    "name": "A B",
                    "address": 4096,
                    "kind": 0,
                    "age": 245,
                    "current_ability": 100,
                    "potential_ability": 120,
                },
                "new_ca": 102,
            },
        ],
    }));
    assert_eq!(
        command,
        Command::WriteCa {
            changes: vec![CaChange {
                player: player(),
                new_ca: 102,
            }],
        }
    );
}

#[test]
fn lists_playable_positions_best_first() {
    let mut ratings = [0u8; 15];
    ratings[3] = 17; // dc
    ratings[5] = 20; // dm
    ratings[7] = 20; // mc
    ratings[12] = 14; // st, below the playable rating
    assert_eq!(playable_positions(&ratings), vec!["dm", "mc", "dc"]);
}

#[test]
fn rejects_an_unknown_command() {
    assert!(serde_json::from_value::<Command>(json!({ "cmd": "nope" })).is_err());
}

#[test]
fn encodes_an_error_response() {
    let response = failure("invalid request");
    assert_eq!(response["ok"], json!(false));
    assert_eq!(response["error"], json!("invalid request"));
}

#[test]
fn rejects_an_empty_list() {
    assert_eq!(validate_unique(&[]), Err("the list is empty".to_owned()));
}

#[test]
fn describes_a_repeated_value_in_hexadecimal() {
    assert_eq!(
        validate_unique(&[0x10, 0x20, 0x10]),
        Err("0x10 appears more than once".to_owned())
    );
}

#[test]
fn accepts_unique_values() {
    assert_eq!(validate_unique(&[1, 2, 3]), Ok(()));
}

#[test]
fn counts_fractional_years_to_one_decimal() {
    let today = date(2026, 7, 13);
    assert_eq!(age_in_tenths(date(2003, 7, 13), today), Ok(230));
    assert_eq!(age_in_tenths(date(2003, 1, 13), today), Ok(234));
    // 差一天满 23 岁：364/365 截断后是 .9，不是 .0。
    assert_eq!(age_in_tenths(date(2003, 7, 14), today), Ok(229));
}

#[test]
fn truncates_to_one_decimal() {
    let today = date(2026, 1, 2);
    // 一天是 1/365 年，约 0.003 年，保留一位后仍是 .0。
    assert_eq!(age_in_tenths(date(2000, 1, 1), today), Ok(260));
    // 36 天约 0.098 年，仍是 .0。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 6)), Ok(260));
    // 37 天约 0.101 年，截断后是 .1。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2026, 2, 7)), Ok(261));
}

#[test]
fn uses_365_days_per_year() {
    // 2000-01-01 到 2028-12-31 按每年 365 天折算：28 年 + 365 天，正好多出 1.0 年。
    assert_eq!(age_in_tenths(date(2000, 1, 1), date(2028, 12, 31)), Ok(290));
}

#[test]
fn accepts_ages_from_one_to_one_hundred() {
    let today = date(2026, 7, 13);
    assert_eq!(age_in_tenths(date(2025, 7, 13), today), Ok(10)); // 1.0
    assert!(age_in_tenths(date(2025, 7, 14), today).is_err()); // 0.9
    assert_eq!(age_in_tenths(date(1926, 7, 13), today), Ok(1000)); // 100.0
    assert!(age_in_tenths(date(1925, 7, 12), today).is_err()); // 101.0
    assert!(age_in_tenths(date(2027, 1, 1), today).is_err()); // future
}

#[test]
fn clamps_february_29_in_non_leap_years() {
    assert_eq!(age_in_tenths(date(2004, 2, 29), date(2026, 2, 28)), Ok(210));
    assert_eq!(age_in_tenths(date(2004, 2, 29), date(2028, 2, 29)), Ok(240));
}

#[test]
fn accepts_abilities_from_one_to_two_hundred() {
    assert!(validate_abilities(1, 1).is_ok());
    assert!(validate_abilities(100, 100).is_ok());
    assert!(validate_abilities(200, 200).is_ok());
    assert!(validate_abilities(0, 200).is_err());
    assert!(validate_abilities(201, 200).is_err());
    assert!(validate_abilities(100, 0).is_err());
    assert!(validate_abilities(100, 201).is_err());
    // CA 不能高于 PA。
    assert!(validate_abilities(150, 100).is_err());
}
