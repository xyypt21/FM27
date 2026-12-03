//! 球队名单的定向读取：从球队自己的球员列表出发，不经过游戏的球员总表。

use std::collections::HashMap;

use fmlibre_core::{PointerList, Session};

use crate::player::{self, TeamPlayer};

/// 读取球队名单中的球员，从球员对象直接读取，不经过游戏的球员总表。
pub(crate) fn team_players(session: &Session, team: u64) -> Result<Vec<TeamPlayer>, String> {
    let Some(list) =
        PointerList::read(&session.process, team + session.layout.team.players).map_err(|error| error.to_string())?
    else {
        return Ok(Vec::new());
    };
    let objects = list.elements(&session.process).map_err(|error| error.to_string())?;
    let mut shifts: HashMap<u64, u64> = HashMap::new();
    Ok(objects
        .into_iter()
        .filter_map(|object| {
            player::read_player(&session.process, &session.layout.player, &session.layout.contract, object, &mut shifts)
        })
        .collect())
}
