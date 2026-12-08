//! 从训练经理的列表读取人类经理执教的俱乐部。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

use crate::read::{read_u32, read_u64};

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 人类经理执教的俱乐部：UID 和对象地址。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Club {
    pub uid: u32,
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 从训练经理的经理列表读取人类经理执教的俱乐部。
pub fn human_clubs(session: &Session) -> Result<Vec<Club>, String> {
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
    let uid = read_u32(process, address + session.layout.club.uid)?;

    Ok(vec![Club { uid, address }])
}
