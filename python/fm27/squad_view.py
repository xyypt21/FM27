"""阵容窗口的一次读取：人类经理的俱乐部、球队和 B 队，以及已同意转会的影响。

只读取内存；读取完成后，阵型和 ACA/APA 规则都在本地计算。已同意离队的球员会被排除，
已同意加盟的球员会被加入，得到游戏届时将拥有的阵容。
"""

from __future__ import annotations

from dataclasses import dataclass
from datetime import datetime

from fm27.bridge import Bridge, BridgeError, Move, Player, Squad
from fm27.growth import age_on
from fm27.settings import GrowthSettings
from fm27.squad import Candidate, FilledSquad, build_squad, depth_quotas, parse_formation


@dataclass(frozen=True)
class Read:
    """一次内存读取的结果，尚未套用阵型规则。"""

    date: str | None
    candidates: tuple[Candidate, ...]
    leaving: int
    joining: int
    transfer_error: str | None


@dataclass(frozen=True)
class SquadView:
    """一次报告，包含游戏日期和状态行显示的计数。"""

    squad: FilledSquad
    date: str | None
    #: 受控球队列出的球员数量（每人只计一次）。
    players: int
    #: 因已同意离队而被排除的球员数量，以及因已同意加盟而加入的球员数量。
    leaving: int
    joining: int
    #: 无法读取已同意转会时的原因。
    transfer_error: str | None
    updated: str


def classify_moves(
    own: set[int], roster: set[int], moves: tuple[Move, ...]
) -> tuple[set[int], set[int]]:
    """把已同意的转会分成离队球员和加盟球员。

    名单中球员的买方不是我方球队时离队；买方是我方球队且尚未计入的球员加盟。
    同时有两类转会的球员按离队处理。深度表和出售列表共用这个结果。
    """
    leaving = {moved.uid for moved in moves if moved.uid in roster and moved.buyer_team not in own}
    counted = set(roster)
    joining: set[int] = set()
    for moved in moves:
        if moved.buyer_team in own and moved.uid not in leaving and moved.uid not in counted:
            counted.add(moved.uid)
            joining.add(moved.uid)
    return leaving, joining


def candidate(player: Player, date: str | None, loaned_out: bool) -> Candidate | None:
    """供阵容规则使用的一名球员；PA 是范围或其他数值不合理时返回 `None`。"""
    if not 1 <= player.current_ability <= 200 or not 1 <= player.potential_ability <= 200:
        return None
    return Candidate(
        uid=player.uid,
        name=player.name,
        age=age_on(player.date_of_birth, date),
        ca=player.current_ability,
        pa=player.potential_ability,
        positions=list(player.positions),
        loaned_out=loaned_out,
        transfer_listed=player.transfer_listed,
    )


def read_squad(bridge: Bridge) -> Read:
    """读取一次人类经理的俱乐部、球队和 B 队，以及它们的球员。仅读取内存。"""
    squad: Squad = bridge.players()
    own = set(squad.teams)

    # 已同意的转会只读取一次；无法读取时保持原阵容不变。
    try:
        moves = bridge.agreed_moves()
        transfer_error = None
    except BridgeError as error:
        # 转会读取失败不应丢掉整个阵容。
        moves = ()
        transfer_error = str(error)

    roster = list(squad.players)
    roster_uids = {player.uid for player in roster}
    leaving, joining_uids = classify_moves(own, roster_uids, moves)

    candidates: list[Candidate] = []
    left = 0
    for player in roster:
        if player.uid in leaving:
            left += 1
            continue
        # 当前球队不属于我们的球员，是租借到其他俱乐部效力。
        loaned_out = player.team is not None and player.team not in own
        converted = candidate(player, squad.game_date, loaned_out)
        if converted is not None:
            candidates.append(converted)

    # 已同意加盟我方球队的球员，从游戏执行转会当天起为我方效力。
    joining = 0
    added: set[int] = set()
    for moved in moves:
        if moved.uid not in joining_uids or moved.uid in added:
            continue
        converted = candidate(moved.player, squad.game_date, False)
        if converted is not None:
            candidates.append(converted)
            added.add(moved.uid)
            joining += 1

    return Read(
        date=squad.game_date,
        candidates=tuple(candidates),
        leaving=left,
        joining=joining,
        transfer_error=transfer_error,
    )


def build_view(read: Read, settings: GrowthSettings) -> SquadView:
    """套用阵型和 ACA/APA 规则；阵型无效或设置无效时抛 `ValueError`。"""
    try:
        formation = parse_formation(settings.formation)
        depth_quotas(formation)
    except ValueError as error:
        raise ValueError(f"Formation: {error}") from error
    squad = build_squad(list(read.candidates), settings)
    return SquadView(
        squad=squad,
        date=read.date,
        players=len(read.candidates),
        leaving=read.leaving,
        joining=read.joining,
        transfer_error=read.transfer_error,
        updated=datetime.now().strftime("%H:%M:%S"),
    )
