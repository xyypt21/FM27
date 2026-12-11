//! 从训练经理读取人类经理控制的俱乐部。
//!
//! 这里只回答“控制哪个俱乐部”。关联球队不转换成所属俱乐部，由 [`crate::teams::linked_teams`]
//! 直接作为球队返回；球队和球员的展开在 [`crate::human`]。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::read_u64;

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 俱乐部：游戏里的组织对象，对应 `db::CLUB`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Club {
    /// 俱乐部对象地址；只在本次进程内有效。
    pub(crate) address: u64,
}

/// 训练经理 keeper 列表里第一个 keeper 记录的俱乐部。
pub(crate) fn keeper_club(session: &Session) -> Result<Club, String> {
    let familiarity = session
        .layout
        .familiarity
        .as_ref()
        .ok_or("this build does not place the training manager")?;
    let place = session
        .manager_place(Manager::Training)
        .ok_or("the training manager was not found")?;
    let process = &session.process;

    let manager = read_u64(process, session.plugin.base + place.rva)?;
    let begin = read_u64(process, manager + familiarity.managers)?;

    let keeper = read_u64(process, begin)?;
    let address = read_u64(process, keeper + familiarity.club)?;

    let club_class = mangled(CLUB_CLASS);
    if class_of(process, &session.plugin, address).as_deref() != Some(club_class.as_str()) {
        return Err(format!("the club at {address:#x} is not a club"));
    }
    Ok(Club { address })
}
