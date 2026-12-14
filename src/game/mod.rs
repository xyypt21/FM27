//! 游戏层：进程读取和 CA 写入。
//!
//! `session` 是对外入口，其余模块负责具体的字段读取、对象识别和写回。

pub mod ability;
pub mod club;
pub mod human;
pub mod memory;
pub mod players;
pub mod session;
pub mod upstream;
