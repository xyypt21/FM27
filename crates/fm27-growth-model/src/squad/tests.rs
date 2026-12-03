use super::*;
use crate::settings::{CapRule, DEFAULT_FORMATION};

fn settings() -> GrowthSettings {
    GrowthSettings::default()
}

fn candidate(uid: u32, name: &str, age: Option<f32>, ca: u16, pa: i16, positions: &[&str]) -> Candidate {
    Candidate {
        uid,
        name: name.to_owned(),
        age,
        ca,
        pa,
        positions: positions.iter().map(|position| (*position).to_owned()).collect(),
        loaned_out: false,
        transfer_listed: false,
    }
}

#[test]
fn the_default_formation_fills_eleven_starters() {
    let formation = parse_formation(DEFAULT_FORMATION).unwrap();
    let quotas: Vec<_> = depth_quotas(&formation).unwrap();
    assert_eq!(quotas.len(), POSITIONS.len()); // 所有位置都会显示，包括未使用的位置
    assert_eq!(quotas.iter().map(|(_, quota)| quota).sum::<usize>(), 2 + 4 + 4 + 8 + 6 + 4 + 4 + 4);
    assert!(quotas.contains(&("GK".to_owned(), 2)));
    assert!(quotas.contains(&("DC".to_owned(), 8)));
    assert!(quotas.contains(&("AMC".to_owned(), 0)));
}

#[test]
fn the_formation_is_checked() {
    assert!(parse_formation("GK 1, DC 3, MC 2, ST 5").is_ok()); // 11 名首发
    assert!(parse_formation("GK 1, DC 3, MC 2, ST 5, AML 0").is_ok()); // 显式写 0 不改变结果
    assert!(parse_formation("GK 1, DC 3, MC 2, ST 4").and_then(|f| depth_quotas(&f)).is_err()); // 10 名
    assert!(parse_formation("GK 1, GK 1, DC 3, MC 2, ST 4").is_err()); // 重复
    assert!(parse_formation("GK 1, XX 10").is_err()); // 未知位置
    assert!(parse_formation("GK=1, DC=3, MC=2, ST=5").is_ok());
    assert!(parse_formation("GK, DC 3, MC 2, ST 6").is_err());
    assert!(parse_formation("").is_err());
}

#[test]
fn counts_and_text_round_trip_in_the_game_order() {
    let formation = parse_formation("GK 1, DC 3, MC 2, AML 0, AMC 1, ST 4").unwrap();
    let counts = position_counts(&formation);
    assert_eq!(counts.len(), POSITIONS.len());
    assert_eq!(counts.iter().find(|(position, _)| position == "AML").unwrap().1, 0);
    assert_eq!(counts.iter().find(|(position, _)| position == "AMC").unwrap().1, 1);
    // 0 不会写入文本；保留的位置仍按游戏顺序排列。
    assert_eq!(formation_text(&counts), "GK 1, DC 3, MC 2, AMC 1, ST 4");
    assert_eq!(position_counts(&parse_formation(&formation_text(&counts)).unwrap()), counts);
}

#[test]
fn counts_from_a_file_are_checked_and_ordered() {
    let counts = counts_from_map([
        ("aml".to_owned(), 0),
        ("AMC".to_owned(), 1),
        ("GK".to_owned(), 1),
        ("DC".to_owned(), 3),
        ("MC".to_owned(), 2),
        ("ST".to_owned(), 4),
    ])
    .unwrap();
    assert_eq!(counts.len(), POSITIONS.len());
    assert_eq!(formation_text(&counts), "GK 1, DC 3, MC 2, AMC 1, ST 4");
    assert!(counts_from_map([("GK".to_owned(), 1), ("XX".to_owned(), 10)]).is_err());
    assert!(counts_from_map([("GK".to_owned(), 1), ("ST".to_owned(), 3)]).is_err());
}

#[test]
fn aca_and_apa_follow_the_growth_rules() {
    let settings = settings(); // 每月 +2，max_age 23，预测年限 2，ACA 增长 0.5
    // 每月 +2 时每年 24 CA。
    assert_eq!(predict_apa(100, 150, Some(21.0), &settings), 148); // 两年，未超过 PA
    assert_eq!(predict_apa(100, 130, Some(18.0), &settings), 130); // PA 更低
    assert_eq!(predict_apa(100, 150, Some(23.0), &settings), 100); // 年龄太大，不再预测
    assert_eq!(predict_apa(100, 150, None, &settings), 100); // 年龄未知

    assert_eq!(predict_aca(100, 150, Some(18.0), &settings), 105); // 18 岁上限为 105，半年可到 112
    assert_eq!(predict_aca(80, 150, Some(18.0), &settings), 92); // 半年 +12 CA，低于上限
    assert_eq!(predict_aca(80, 200, Some(21.0), &settings), 92); // 半年 +12 CA，低于 PA
    assert_eq!(predict_aca(140, 150, Some(21.0), &settings), 140); // 21 岁上限为 135，已超过
    assert_eq!(predict_aca(80, 150, None, &settings), 80);
}

#[test]
fn one_versatile_player_can_fill_several_positions() {
    let settings = settings();
    let players = vec![candidate(1, "Best", Some(20.0), 100, 150, &["mc", "amc", "dm"])];
    let report = build_squad(&players, &settings).unwrap();
    let filled: Vec<_> = report.positions.iter().map(|line| line.count()).collect();
    // 默认阵型中只有实际使用的位置能被填满，而且全部由同一名球员填补。
    let mc = report.positions.iter().find(|line| line.position == "MC").unwrap();
    let amc = report.positions.iter().find(|line| line.position == "AMC").unwrap();
    assert_eq!(mc.count(), 1);
    assert_eq!(amc.quota, 0);
    assert_eq!(amc.status(), "not used");
    assert_eq!(report.unique, 1);
    assert_eq!(filled.iter().sum::<usize>(), 1);
    assert!(report.unused.is_empty());
}

#[test]
fn a_position_with_no_starters_needs_nobody() {
    let settings = GrowthSettings { formation: "GK 1, DC 4, MC 4, ST 2, AML 0".to_owned(), ..settings() };
    let players = vec![candidate(1, "Winger", Some(20.0), 100, 150, &["aml"])];
    let report = build_squad(&players, &settings).unwrap();
    let aml = report.positions.iter().find(|line| line.position == "AML").unwrap();
    assert_eq!(aml.quota, 0);
    assert_eq!(aml.count(), 0);
    assert_eq!(aml.missing, 0);
    assert_eq!(aml.status(), "not used");
    // 他只能踢未使用的位置，因此阵容中没有他的位置。
    assert_eq!(report.unused.len(), 1);
    assert_eq!(report.unique, 0);
}

#[test]
fn players_are_ranked_by_aca_then_apa() {
    let settings = settings();
    let players =
        vec![candidate(1, "Low", Some(22.0), 100, 150, &["mc"]), candidate(2, "High", Some(20.0), 120, 150, &["mc"])];
    let entries = prepare(&players, &settings);
    assert_eq!(entries[0].name, "High");
    assert_eq!(entries[1].name, "Low");
    assert!(entries[0].aca >= entries[1].aca);
}

#[test]
fn the_floor_is_the_bottom_fifth() {
    assert_eq!(apa_floor([10, 20, 30, 40, 50]), Some(10));
    assert_eq!(apa_floor([10, 20, 30, 40, 50, 60]), Some(20)); // ceil(1.2) = 2
    assert_eq!(apa_floor([7]), Some(7));
    assert_eq!(apa_floor(std::iter::empty::<i32>()), None);
    assert_eq!(apa_floor([5, 5, 5, 5, 5]), Some(5)); // 与底线相同的都算弱球员
}

#[test]
fn a_weak_player_needs_one_cover_and_two_need_two() {
    // 无论阵型如何，门将配额都是 2，因此这里留下一个弱球员和一个替补。
    let settings = GrowthSettings { formation: "GK 11".to_owned(), ..settings() };
    let players = vec![
        candidate(1, "Selected A", Some(20.0), 120, 200, &["gk"]),
        candidate(2, "Selected B", Some(20.0), 115, 150, &["gk"]),
        candidate(3, "Cover", Some(20.0), 104, 160, &["gk"]),
    ];
    let report = build_squad(&players, &settings).unwrap();
    let gk = report.positions.iter().find(|line| line.position == "GK").unwrap();
    assert_eq!(gk.count(), 2);
    assert_eq!(gk.weak, 1); // 底线是两人 APA 中较低的那个
    assert_eq!(gk.covers.len(), 1);
    assert_eq!(gk.missing, 0);
    assert_eq!(gk.gap_score, 0);
    assert!(gk.status().starts_with("covered by"));
}

#[test]
fn a_gap_is_scored_by_how_far_its_uncovered_weak_players_fall() {
    assert_eq!(gap_score(40, &[10, 30], 2), 42); // floor − 10 + 1，以及 floor − 30 + 1
    assert_eq!(gap_score(40, &[10, 30], 1), 11); // 替补先覆盖更弱的球员
    assert_eq!(gap_score(40, &[10, 30], 0), 0);
}

#[test]
fn an_empty_position_is_reported_and_loans_are_split() {
    let settings = settings();
    let mut loaned = candidate(9, "Loaned out", Some(20.0), 100, 150, &["st"]);
    loaned.loaned_out = true;
    let report = build_squad(&[loaned], &settings).unwrap();
    let st = report.positions.iter().find(|line| line.position == "ST").unwrap();
    assert_eq!(st.status(), "empty");
    assert_eq!(report.loaned_out.len(), 1);
    assert_eq!(report.unique, 0);
}

#[test]
fn sell_rules() {
    let settings = settings(); // max_age 23，预测年限 2 → 分界 21
    let mut players = Vec::new();
    // 填满阵容，让其他人成为剩余球员。
    for (uid, position) in (1..=8).zip(["gk", "gk", "dc", "dc", "dc", "dc", "mc", "st"]) {
        players.push(candidate(uid, "Squad", Some(20.0), 150, 200, &[position]));
    }
    players.push(candidate(20, "Old", Some(24.0), 100, 150, &["sw"]));
    players.push(candidate(21, "Cutoff", Some(22.0), 20, 60, &["sw"]));
    players.push(candidate(22, "Young", Some(21.0), 20, 60, &["sw"]));
    players.push(candidate(23, "Unknown", None, 20, 60, &["sw"]));
    let report = build_squad(&players, &settings).unwrap();
    let names: Vec<_> = report.sell.iter().map(|sale| sale.player.name.as_str()).collect();
    assert!(names.contains(&"Old"));
    assert!(names.contains(&"Cutoff"));
    assert!(!names.contains(&"Young"));
    assert!(!names.contains(&"Unknown"));
    assert!(
        report.sell[0].player.age.unwrap_or_default() >= report.sell.last().unwrap().player.age.unwrap_or_default()
    );
}

#[test]
fn max_age_and_sell_age_are_separate_cutoffs() {
    let mut players = Vec::new();
    for (uid, position) in (1..=8).zip(["gk", "gk", "dc", "dc", "dc", "dc", "mc", "st"]) {
        players.push(candidate(uid, "Squad", Some(20.0), 150, 200, &[position]));
    }
    players.push(candidate(20, "Old", Some(24.0), 100, 150, &["sw"]));
    players.push(candidate(21, "Cutoff", Some(22.0), 20, 60, &["sw"]));
    players.push(candidate(22, "Young", Some(21.0), 20, 60, &["sw"]));

    let mut settings = settings(); // max_age 23
    settings.sell_age = Some(20);
    let report = build_squad(&players, &settings).unwrap();
    let names: Vec<_> = report.sell.iter().map(|sale| sale.player.name.as_str()).collect();
    assert!(names.contains(&"Young")); // 21 > 20 且 APA 低
    assert!(names.contains(&"Cutoff"));
    assert!(names.contains(&"Old")); // 24 > 23，无论 APA 如何

    settings.sell_age = Some(30);
    let report = build_squad(&players, &settings).unwrap();
    let names: Vec<_> = report.sell.iter().map(|sale| sale.player.name.as_str()).collect();
    assert_eq!(names, ["Old"]); // 只剩硬性的 max_age 分界
}

#[test]
fn a_transfer_listed_player_is_not_a_sell_candidate() {
    let settings = settings();
    let mut players = Vec::new();
    // 填满阵容，让其他人成为剩余球员。
    for (uid, position) in (1..=8).zip(["gk", "gk", "dc", "dc", "dc", "dc", "mc", "st"]) {
        players.push(candidate(uid, "Squad", Some(20.0), 150, 200, &[position]));
    }
    let mut listed = candidate(20, "Listed", Some(24.0), 100, 150, &["sw"]);
    listed.transfer_listed = true;
    players.push(listed);
    players.push(candidate(21, "Free", Some(24.0), 100, 150, &["sw"]));
    let report = build_squad(&players, &settings).unwrap();
    let names: Vec<_> = report.sell.iter().map(|sale| sale.player.name.as_str()).collect();
    assert!(!names.contains(&"Listed"));
    assert!(names.contains(&"Free"));
}

#[test]
fn a_bad_formation_is_an_error() {
    let settings = GrowthSettings { formation: "GK 1".to_owned(), cap: CapRule::default(), ..Default::default() };
    assert!(build_squad(&[], &settings).is_err());
}
