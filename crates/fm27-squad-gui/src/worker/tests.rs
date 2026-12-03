use super::*;

struct StubMove {
    uid: u32,
    buyer: u64,
}

impl MoveFacts for StubMove {
    fn uid(&self) -> u32 {
        self.uid
    }

    fn buyer(&self) -> u64 {
        self.buyer
    }
}

#[test]
fn an_agreed_move_takes_a_player_out_and_brings_one_in() {
    let own = HashSet::from([10, 11]);
    let roster = HashSet::from([1, 2, 3]);
    let moves = [
        StubMove { uid: 1, buyer: 20 }, // 其他俱乐部：离队
        StubMove { uid: 2, buyer: 10 }, // 我方球队：留下
        StubMove { uid: 4, buyer: 11 }, // 我方球队：加盟
        StubMove { uid: 5, buyer: 20 }, // 其他俱乐部，与我方无关：忽略
    ];
    let (leaving, joining) = classify_moves(&own, &roster, &moves);
    assert_eq!(leaving, HashSet::from([1]));
    assert_eq!(joining, HashSet::from([4]));
}

#[test]
fn a_player_with_moves_both_ways_is_leaving() {
    let own = HashSet::from([10]);
    let roster = HashSet::from([1]);
    let moves = [StubMove { uid: 1, buyer: 20 }, StubMove { uid: 1, buyer: 10 }];
    let (leaving, joining) = classify_moves(&own, &roster, &moves);
    assert_eq!(leaving, HashSet::from([1]));
    assert!(joining.is_empty());
}
