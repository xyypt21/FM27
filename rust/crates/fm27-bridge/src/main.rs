//! 启动 JSON 桥：从标准输入读命令，向标准输出写响应。

#![cfg(windows)]

mod bridge;
mod club;
mod command;
mod core;
mod handlers;
mod human;
mod players;
mod teams;
mod upstream;

#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod tests;

pub(crate) use core::{
    check_ability, check_age, connect, connect_writable, duplicate, game_status, read_u16,
    read_u32, read_u64, write_player_ability,
};
pub(crate) use fmlibre_core::Session;
pub(crate) use human::human_team_players;
pub(crate) use players::Player;

fn main() {
    bridge::run_bridge();
}
