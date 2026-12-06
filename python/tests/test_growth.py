from fm27.bridge import (
    BridgeError,
    Club,
    Failed,
    Player,
    Squad,
    Status,
    WriteResult,
    Written,
)
from fm27.growth import (
    Step,
    age_on,
    decide,
    month_key_of,
    plan_growth,
    settle,
)
from fm27.settings import GrowthSettings

MONTH = 2026 * 12 + 11


def player(
    uid: int,
    *,
    name: str = "Player",
    birth: str | None = "2000-01-01",
    ca: int = 100,
    pa: int = 150,
    positions: tuple[str, ...] = ("MC",),
    team: int | None = 10,
    address: int = 0x1000,
) -> Player:
    return Player(
        uid=uid,
        name=name,
        date_of_birth=birth,
        current_ability=ca,
        potential_ability=pa,
        transfer_listed=False,
        loan_listed=False,
        positions=positions,
        team=team,
        employer_team=10,
        address=address,
        shift=0,
    )


def squad(*players: Player, game_date: str | None = "2026-07-18") -> Squad:
    return Squad(
        club=Club(uid=899, address=0x9000),
        game_date=game_date,
        teams=(10, 11),
        players=tuple(players),
    )


def test_a_same_month_does_nothing() -> None:
    assert decide((3, 3), MONTH, MONTH) is Step.IDLE


def test_the_first_month_is_remembered_without_writing() -> None:
    assert decide((3, 3), None, MONTH) is Step.REMEMBER


def test_a_new_month_settles() -> None:
    assert decide((3, 3), MONTH, MONTH + 1) is Step.SETTLE


def test_a_backward_month_without_a_load_does_nothing() -> None:
    assert decide((3, 3), MONTH + 1, MONTH) is Step.IDLE


def test_a_load_resets_the_month() -> None:
    assert decide((3, 4), MONTH, MONTH) is Step.RESET


def test_a_load_beats_the_month() -> None:
    assert decide((3, 4), MONTH, MONTH + 1) is Step.RESET


def test_an_unreadable_date_does_nothing() -> None:
    assert decide((3, 3), MONTH, None) is Step.IDLE


def test_an_unreadable_counter_falls_back_to_the_date() -> None:
    assert decide((None, None), MONTH, MONTH + 1) is Step.SETTLE


def test_month_keys_order_across_years_and_parse_text() -> None:
    assert month_key_of("2026-12-31") == month_key_of("2027-01-01") - 1
    assert month_key_of("2026-07-06") == 2026 * 12 + 7
    assert month_key_of(None) is None
    assert month_key_of("not a date") is None


def test_age_comes_from_the_two_date_texts() -> None:
    assert abs(age_on("2000-07-21", "2026-07-18") - 25.9) < 0.05
    assert age_on(None, "2026-07-18") is None
    assert age_on("2000-07-21", None) is None


def test_the_plan_skips_players_who_cannot_grow_and_sorts_by_age() -> None:
    players = (
        player(1, name="Older", birth="2007-07-18", ca=100, pa=150),
        player(2, name="Younger", birth="2008-01-18", ca=100, pa=150),
        player(3, name="Too old", birth="2000-01-01", ca=100, pa=150),
        player(4, name="Bad PA", birth="2008-01-18", ca=100, pa=-8),
        player(4, name="Duplicate", birth="2008-01-18", ca=100, pa=150),
    )
    plan = plan_growth(squad(*players), GrowthSettings())
    assert [change.name for change in plan.changes] == ["Younger", "Older"]
    assert plan.considered == 4  # UID 4 只算一次
    assert plan.changes[0].new_ca == 102
    assert plan.changes[0].cap == 120  # 18.4 岁已在 80% PA 档


def test_a_plan_with_no_readable_date_has_no_changes() -> None:
    plan = plan_growth(squad(player(1), game_date=None), GrowthSettings())
    assert plan.date is None
    assert plan.considered == 1
    assert plan.changes == ()


class FakeBridge:
    def __init__(self, result: WriteResult | None, writes_allowed: bool = True) -> None:
        self.result = result
        self.writes_allowed = writes_allowed
        self.changes = None

    def status(self) -> Status:
        return Status(connected=True, game_date="2026-07-18", loads=1, writes_allowed=self.writes_allowed)

    def write_ca(self, changes):
        self.changes = changes
        if self.result is None:
            raise BridgeError("write failed")
        return self.result


def test_settle_reports_written_and_failed_changes_by_name() -> None:
    plan = plan_growth(
        squad(
            player(1, name="First", birth="2008-07-18"),
            player(2, name="Second", birth="2009-07-18"),
        ),
        GrowthSettings(),
    )
    result = WriteResult(
        written=(Written(uid=1, new_ca=102),),
        failed=(Failed(uid=2, reason="CA changed since the plan"),),
    )
    bridge = FakeBridge(result)
    written, failed = settle(bridge, plan)
    assert [change.name for change in written] == ["First"]
    assert failed == ("Second: CA changed since the plan",)
    assert [change.uid for change in bridge.changes] == [2, 1]


def test_settle_refuses_a_build_that_cannot_write() -> None:
    plan = plan_growth(squad(player(1, birth="2008-07-18")), GrowthSettings())
    bridge = FakeBridge(None, writes_allowed=False)
    try:
        settle(bridge, plan)
    except RuntimeError as error:
        assert "cannot write" in str(error)
    else:
        raise AssertionError("settle should refuse a read-only build")
