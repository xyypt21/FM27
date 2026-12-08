//! 从训练经理的列表读取人类经理执教的俱乐部。

use fmlibre_core::rtti::{class_of, mangled};
use fmlibre_core::{Manager, Session};

/// 训练经理最多为多少名人类经理保存记录；超出的列表按异常处理。
const MOST_MANAGERS: u64 = 64;

/// 俱乐部对象的类名，按游戏 C++ 代码的写法；和 layout 一样绑定当前 build。
const CLUB_CLASS: &str = "db::CLUB";

/// 人类经理执教的俱乐部：UID 和对象地址。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Club {
    pub uid: u32,
    /// 俱乐部对象地址；只在本次进程内有效。
    pub address: u64,
}

/// 从训练经理的经理列表读取人类经理执教的俱乐部，按 UID 去重。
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
    let read = |at: u64| {
        process
            .read_u64(at)
            .map_err(|error| format!("could not read {at:#x}: {error}"))
    };

    let manager = read(session.plugin.base + place.rva)?;
    let begin = read(manager + familiarity.managers)?;
    let end = read(manager + familiarity.managers + 8)?;
    if end < begin || !(end - begin).is_multiple_of(8) || end - begin > 8 * MOST_MANAGERS {
        return Err(format!(
            "the training manager's keeper list {begin:#x}..{end:#x} is not a list of managers"
        ));
    }

    let club_class = mangled(CLUB_CLASS);
    let mut clubs: Vec<Club> = Vec::new();
    for at in (begin..end).step_by(8) {
        let keeper = read(at)?;
        let address = read(keeper + familiarity.club)?;
        let Some(class) = class_of(process, &session.plugin, address) else {
            return Err(format!("the club at {address:#x} is not a game object"));
        };
        if class != club_class {
            return Err(format!(
                "the club at {address:#x} is {class}, not {CLUB_CLASS}"
            ));
        }
        let uid = process
            .read_u32(address + session.layout.club.uid)
            .map_err(|error| format!("could not read the club UID at {address:#x}: {error}"))?;
        if !clubs.iter().any(|club| club.uid == uid) {
            clubs.push(Club { uid, address });
        }
    }

    if clubs.is_empty() {
        return Err("the training manager keeps no human club (is a save loaded?)".to_owned());
    }
    Ok(clubs)
}
