import pytest

from fm27.settings import DEFAULT_FORMATION, GrowthSettings
from fm27.squad import (
    Candidate,
    POSITIONS,
    _apa_floor,
    _gap_score,
    build_squad,
    counts_from_map,
    depth_quotas,
    formation_text,
    parse_formation,
    position_counts,
    predict_aca,
    predict_apa,
    prepare,
)


def candidate(
    uid: int,
    name: str,
    age: float | None,
    ca: int,
    pa: int,
    positions: list[str],
) -> Candidate:
    return Candidate(uid, name, age, ca, pa, positions)


def test_the_default_formation_fills_eleven_starters() -> None:
    formation = parse_formation(DEFAULT_FORMATION)
    quotas = depth_quotas(formation)
    assert len(quotas) == len(POSITIONS)  # 所有位置都会显示，包括未使用的位置
    assert sum(quota for _, quota in quotas) == 2 + 4 + 4 + 8 + 6 + 4 + 4 + 4
    assert ("GK", 2) in quotas
    assert ("DC", 8) in quotas
    assert ("AMC", 0) in quotas


def test_the_formation_is_checked() -> None:
    assert parse_formation("GK 1, DC 3, MC 2, ST 5") == [("GK", 1), ("DC", 3), ("MC", 2), ("ST", 5)]
    assert parse_formation("GK 1, DC 3, MC 2, ST 5, AML 0")  # 显式写 0 不改变结果
    ten = parse_formation("GK 1, DC 3, MC 2, ST 4")
    with pytest.raises(ValueError):
        depth_quotas(ten)  # 10 名
    with pytest.raises(ValueError):
        parse_formation("GK 1, GK 1, DC 3, MC 2, ST 4")  # 重复
    with pytest.raises(ValueError):
        parse_formation("GK 1, XX 10")  # 未知位置
    assert parse_formation("GK=1, DC=3, MC=2, ST=5")  # = 与空格等价
    with pytest.raises(ValueError):
        parse_formation("GK, DC 3, MC 2, ST 6")
    with pytest.raises(ValueError):
        parse_formation("")


def test_counts_and_text_round_trip_in_the_game_order() -> None:
    formation = parse_formation("GK 1, DC 3, MC 2, AML 0, AMC 1, ST 4")
    counts = position_counts(formation)
    assert len(counts) == len(POSITIONS)
    assert dict(counts)["AML"] == 0
    assert dict(counts)["AMC"] == 1
    # 0 不会写入文本；保留的位置仍按游戏顺序排列。
    assert formation_text(counts) == "GK 1, DC 3, MC 2, AMC 1, ST 4"
    assert position_counts(parse_formation(formation_text(counts))) == counts


def test_counts_from_a_file_are_checked_and_ordered() -> None:
    counts = counts_from_map(
        [("aml", 0), ("AMC", 1), ("GK", 1), ("DC", 3), ("MC", 2), ("ST", 4)]
    )
    assert len(counts) == len(POSITIONS)
    assert formation_text(counts) == "GK 1, DC 3, MC 2, AMC 1, ST 4"
    with pytest.raises(ValueError):
        counts_from_map([("GK", 1), ("XX", 10)])
    with pytest.raises(ValueError):
        counts_from_map([("GK", 1), ("ST", 3)])


def test_aca_and_apa_follow_the_growth_rules() -> None:
    settings = GrowthSettings()  # 每月 +2，max_age 23，预测年限 2，ACA 增长 0.5
    # 每月 +2 时每年 24 CA。
    assert predict_apa(100, 150, 21.0, settings) == 148  # 两年，未超过 PA
    assert predict_apa(100, 130, 18.0, settings) == 130  # PA 更低
    assert predict_apa(100, 150, 23.0, settings) == 100  # 年龄太大，不再预测
    assert predict_apa(100, 150, None, settings) == 100  # 年龄未知

    assert predict_aca(100, 150, 18.0, settings) == 105  # 18 岁上限为 105，半年可到 112
    assert predict_aca(80, 150, 18.0, settings) == 92  # 半年 +12 CA，低于上限
    assert predict_aca(80, 200, 21.0, settings) == 92  # 半年 +12 CA，低于 PA
    assert predict_aca(140, 150, 21.0, settings) == 140  # 21 岁上限为 135，已超过
    assert predict_aca(80, 150, None, settings) == 80


def test_one_versatile_player_can_fill_several_positions() -> None:
    settings = GrowthSettings()
    players = [candidate(1, "Best", 20.0, 100, 150, ["mc", "amc", "dm"])]
    report = build_squad(players, settings)
    mc = next(line for line in report.positions if line.position == "MC")
    amc = next(line for line in report.positions if line.position == "AMC")
    assert mc.count() == 1
    assert amc.quota == 0
    assert amc.status() == "not used"
    assert report.unique == 1
    assert sum(line.count() for line in report.positions) == 1
    assert report.unused == []


def test_a_position_with_no_starters_needs_nobody() -> None:
    settings = GrowthSettings(formation="GK 1, DC 4, MC 4, ST 2, AML 0")
    players = [candidate(1, "Winger", 20.0, 100, 150, ["aml"])]
    report = build_squad(players, settings)
    aml = next(line for line in report.positions if line.position == "AML")
    assert aml.quota == 0
    assert aml.count() == 0
    assert aml.missing == 0
    assert aml.status() == "not used"
    # 他只能踢未使用的位置，因此阵容中没有他的位置。
    assert len(report.unused) == 1
    assert report.unique == 0


def test_players_are_ranked_by_aca_then_apa() -> None:
    settings = GrowthSettings()
    players = [
        candidate(1, "Low", 22.0, 100, 150, ["mc"]),
        candidate(2, "High", 20.0, 120, 150, ["mc"]),
    ]
    entries = prepare(players, settings)
    assert entries[0].name == "High"
    assert entries[1].name == "Low"
    assert entries[0].aca >= entries[1].aca


def test_the_floor_is_the_bottom_fifth() -> None:
    assert _apa_floor([10, 20, 30, 40, 50]) == 10
    assert _apa_floor([10, 20, 30, 40, 50, 60]) == 20  # ceil(1.2) = 2
    assert _apa_floor([7]) == 7
    assert _apa_floor([]) is None
    assert _apa_floor([5, 5, 5, 5, 5]) == 5  # 与底线相同的都算弱球员


def test_a_weak_player_needs_one_cover_and_two_need_two() -> None:
    # 无论阵型如何，门将配额都是 2，因此这里留下一个弱球员和一个替补。
    settings = GrowthSettings(formation="GK 11")
    players = [
        candidate(1, "Selected A", 20.0, 120, 200, ["gk"]),
        candidate(2, "Selected B", 20.0, 115, 150, ["gk"]),
        candidate(3, "Cover", 20.0, 104, 160, ["gk"]),
    ]
    report = build_squad(players, settings)
    gk = next(line for line in report.positions if line.position == "GK")
    assert gk.count() == 2
    assert gk.weak == 1  # 底线是两人 APA 中较低的那个
    assert len(gk.covers) == 1
    assert gk.missing == 0
    assert gk.gap_score == 0
    assert gk.status().startswith("covered by")


def test_a_gap_is_scored_by_how_far_its_uncovered_weak_players_fall() -> None:
    assert _gap_score(40, [10, 30], 2) == 42  # floor − 10 + 1，以及 floor − 30 + 1
    assert _gap_score(40, [10, 30], 1) == 11  # 替补先覆盖更弱的球员
    assert _gap_score(40, [10, 30], 0) == 0


def test_an_empty_position_is_reported_and_loans_are_split() -> None:
    settings = GrowthSettings()
    loaned = candidate(9, "Loaned out", 20.0, 100, 150, ["st"])
    loaned.loaned_out = True
    report = build_squad([loaned], settings)
    st = next(line for line in report.positions if line.position == "ST")
    assert st.status() == "empty"
    assert len(report.loaned_out) == 1
    assert report.unique == 0


def _squad_players() -> list[Candidate]:
    players = []
    for uid, position in zip(range(1, 9), ["gk", "gk", "dc", "dc", "dc", "dc", "mc", "st"]):
        players.append(candidate(uid, "Squad", 20.0, 150, 200, [position]))
    return players


def test_sell_rules() -> None:
    settings = GrowthSettings()  # max_age 23，预测年限 2 → 分界 21
    players = _squad_players()
    players.append(candidate(20, "Old", 24.0, 100, 150, ["sw"]))
    players.append(candidate(21, "Cutoff", 22.0, 20, 60, ["sw"]))
    players.append(candidate(22, "Young", 21.0, 20, 60, ["sw"]))
    players.append(candidate(23, "Unknown", None, 20, 60, ["sw"]))
    report = build_squad(players, settings)
    names = [sale.player.name for sale in report.sell]
    assert "Old" in names
    assert "Cutoff" in names
    assert "Young" not in names
    assert "Unknown" not in names
    assert report.sell[0].player.age >= report.sell[-1].player.age


def test_max_age_and_sell_age_are_separate_cutoffs() -> None:
    players = _squad_players()
    players.append(candidate(20, "Old", 24.0, 100, 150, ["sw"]))
    players.append(candidate(21, "Cutoff", 22.0, 20, 60, ["sw"]))
    players.append(candidate(22, "Young", 21.0, 20, 60, ["sw"]))

    settings = GrowthSettings()  # max_age 23
    settings.sell_age = 20
    names = [sale.player.name for sale in build_squad(players, settings).sell]
    assert "Young" in names  # 21 > 20 且 APA 低
    assert "Cutoff" in names
    assert "Old" in names  # 24 > 23，无论 APA 如何

    settings.sell_age = 30
    names = [sale.player.name for sale in build_squad(players, settings).sell]
    assert names == ["Old"]  # 只剩硬性的 max_age 分界


def test_a_transfer_listed_player_is_not_a_sell_candidate() -> None:
    settings = GrowthSettings()
    players = _squad_players()
    listed = candidate(20, "Listed", 24.0, 100, 150, ["sw"])
    listed.transfer_listed = True
    players.append(listed)
    players.append(candidate(21, "Free", 24.0, 100, 150, ["sw"]))
    names = [sale.player.name for sale in build_squad(players, settings).sell]
    assert "Listed" not in names
    assert "Free" in names


def test_a_bad_formation_is_an_error() -> None:
    settings = GrowthSettings(formation="GK 1")
    with pytest.raises(ValueError):
        build_squad([], settings)
