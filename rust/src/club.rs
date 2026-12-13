//! 俱乐部和球队对象的定位。
//!
//! 从训练经理的 keeper 记录找到主控俱乐部，再按 layout 里的偏移读取俱乐部自己的
//! 球队列表和关联球队列表（例如 B 队）。每个结果都用 RTTI 类名确认类型，类名不对
//! 时报错，不静默跳过。
//!
//! 关联球队本身就是 `db::TEAM`，这里直接返回球队地址，不再转换成所属俱乐部，也不
//! 再去对方的球队列表里展开。俱乐部和球队都只返回对象地址：地址只在本次进程内有效，
//! 且由 `db::CLUB`、`db::TEAM` 的类名检查保证含义。名单展开和聚合在
//! [`crate::human`]，租借判断在 [`crate::players`]。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::memory::read_u64;
use crate::upstream::PointerList;

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 球队对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const TEAM_CLASS: &str = "db::TEAM";

/// 训练经理 keeper 列表里第一个 keeper 记录对应的主控俱乐部地址。
///
/// 读取顺序是 `plugin.base + place.rva` → keeper 列表 → 第一个 keeper → 俱乐部。
/// 正常存档只有一个 human manager，所以只读第一个 keeper，不遍历列表。
///
/// # Errors
///
/// 当前 build 没有放置训练经理、训练经理找不到、任一步内存读取失败，或读到的对象
/// 不是 `db::CLUB` 时返回错误。
pub(crate) fn read_managed_club(session: &Session) -> Result<u64, String> {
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
    Ok(address)
}

/// 读俱乐部对象里的关联球队列表，例如 B 队。
///
/// 关联球队本身就是 `db::TEAM`，这里直接返回球队地址，不再转换成所属俱乐部。
///
/// # Errors
///
/// 列表不是合法的指针列表，或其中某项不是 `db::TEAM` 时返回错误。
pub(crate) fn read_affiliated_teams(session: &Session, club: u64) -> Result<Vec<u64>, String> {
    let Some(offset) = session.layout.club.linked_teams else {
        return Ok(Vec::new());
    };
    read_team_list(session, club, offset)
}

/// 判断 `club` 是否把 `team` 列为关联球队，例如 B 队。
///
/// 关联球队的球员不算租借：他们和主俱乐部同属一个组织，游戏也没有为他们记录租借。
pub(crate) fn links_team(session: &Session, club: u64, team: u64) -> Result<bool, String> {
    Ok(read_affiliated_teams(session, club)?.contains(&team))
}

/// 读 `club` 在 `offset` 处的球队指针列表，并确认每一项都是 `db::TEAM`。
///
/// `layout.club.teams` 和 `layout.club.linked_teams` 都走这里，区别只在偏移。
/// 头部全零时按空列表处理。
///
/// # Errors
///
/// 列表本身不是合法指针列表、某项类名不对，或读取列表失败时返回错误。
pub(crate) fn read_team_list(
    session: &Session,
    club: u64,
    offset: u64,
) -> Result<Vec<u64>, String> {
    let process = &session.process;
    let teams = PointerList::read_or_empty(process, club + offset)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("club {club:#x}: its team list is not a valid list"))?
        .elements(process)
        .map_err(|error| error.to_string())?;
    let team_class = mangled(TEAM_CLASS);
    for &team in &teams {
        if class_of(process, &session.plugin, team).as_deref() != Some(team_class.as_str()) {
            return Err(format!("the team at {team:#x} is not a team"));
        }
    }
    Ok(teams)
}
