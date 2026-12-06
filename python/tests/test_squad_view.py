from fm27.bridge import BridgeError, Club, Move, Player, Squad
from fm27.settings import GrowthSettings
from fm27.squad_view import build_view, classify_moves, read_squad


def player(
    uid: int,
    *,
    name: str = "Player",
    birth: str | None = "2000-01-01",
    ca: int = 100,
    pa: int = 150,
    positions: tuple[str, ...] = ("MC",),
    team: int | None = 10,
    transfer_listed: bool = False,
) -> Player:
    return Player(
        uid=uid,
        name=name,
        date_of_birth=birth,
        current_ability=ca,
        potential_ability=pa,
        transfer_listed=transfer_listed,
        loan_listed=False,
        positions=positions,
        team=team,
        employer_team=10,
        address=0x1000 + uid,
        shift=0,
    )


def move(uid: int, buyer: int, *, name: str = "Player", team: int | None = 10) -> Move:
    moved = player(uid, name=name, team=team)
    return Move(
        uid=uid,
        name=name,
        buyer_team=buyer,
        seller_team=20,
        move_day="2027-01-01",
        loan=False,
        player=moved,
    )


class StubMove:
    def __init__(self, uid: int, buyer: int) -> None:
        self.uid = uid
        self.buyer_team = buyer


def test_an_agreed_move_takes_a_player_out_and_brings_one_in() -> None:
    own = {10, 11}
    roster = {1, 2, 3}
    moves = (
        StubMove(1, 20),  # 其他俱乐部：离队
        StubMove(2, 10),  # 我方球队：留下
        StubMove(4, 11),  # 我方球队：加盟
        StubMove(5, 20),  # 其他俱乐部，与我方无关：忽略
    )
    leaving, joining = classify_moves(own, roster, moves)
    assert leaving == {1}
    assert joining == {4}


def test_a_player_with_moves_both_ways_is_leaving() -> None:
    leaving, joining = classify_moves({10}, {1}, (StubMove(1, 20), StubMove(1, 10)))
    assert leaving == {1}
    assert joining == set()


class FakeBridge:
    def __init__(self, squad: Squad, moves=(), transfer_error: str | None = None) -> None:
        self.squad = squad
        self.moves = moves
        self.transfer_error = transfer_error

    def players(self) -> Squad:
        return self.squad

    def agreed_moves(self):
        if self.transfer_error is not None:
            raise BridgeError(self.transfer_error)
        return tuple(self.moves)


def sample_squad() -> Squad:
    return Squad(
        club=Club(uid=899, address=0x9000),
        game_date="2026-07-18",
        teams=(10, 11),
        players=(
            player(1, name="Leaving"),
            player(2, name="On loan", team=20),
            player(3, name="Staying"),
            player(4, name="Bad PA", pa=-8),
        ),
    )


def test_read_squad_applies_moves_and_splits_loans() -> None:
    squad = sample_squad()
    bridge = FakeBridge(
        squad,
        moves=(move(1, 20), move(3, 10), move(5, 11, name="Joining")),
    )
    read = read_squad(bridge)
    names = [candidate.name for candidate in read.candidates]
    assert names == ["On loan", "Staying", "Joining"]
    assert read.leaving == 1
    assert read.joining == 1
    assert read.transfer_error is None
    assert read.candidates[0].loaned_out is True
    assert read.candidates[1].loaned_out is False
    assert read.candidates[2].loaned_out is False


def test_a_transfer_failure_keeps_the_roster() -> None:
    read = read_squad(FakeBridge(sample_squad(), transfer_error="cannot read transfers"))
    assert read.transfer_error == "cannot read transfers"
    assert read.leaving == 0
    assert read.joining == 0
    assert len(read.candidates) == 3  # PA 无效的球员仍然被跳过


def test_an_invalid_formation_is_reported_before_the_squad() -> None:
    read = read_squad(FakeBridge(sample_squad()))
    try:
        build_view(read, GrowthSettings(formation="GK 1"))
    except ValueError as error:
        assert str(error).startswith("Formation:")
    else:
        raise AssertionError("the invalid formation should be rejected")


def test_the_view_counts_distinct_players() -> None:
    read = read_squad(FakeBridge(sample_squad()))
    view = build_view(read, GrowthSettings(formation="GK 1, DC 4, MC 4, ST 2"))
    assert view.players == 3
    assert view.date == "2026-07-18"
    assert view.squad.unique >= 1
