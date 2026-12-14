//! FM27 的常驻 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 请求用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{...},"new_ca":102}]}
//! ```
//!
//! 启动时建立只读会话；`write_ca` 写入前换成读写会话，写完再切回只读。关闭标准输入
//! 时退出。会话只存在于本进程内，游戏退出或读档后需要重启桥进程。Rust 只做定向读取
//! 和 CA 写入，不计算增长规则，也不判断月份。
//!
//! 模块按职责拆分：`memory` 提供定宽读写，`ability` 做数值校验和年龄计算，`upstream`
//! 保存上游副本，`club` 定位俱乐部和球队，`players` 读写单个球员，`human` 展开名单，
//! `instance` 限制单实例，`protocol` 定义 JSON 形状，`game_session` 连接游戏，`commands`
//! 实现三个命令，`server` 运行主循环。
//!
//! 构建 rustdoc：
//!
//! ```text
//! cargo doc --document-private-items --no-deps --open
//! ```

#![cfg(windows)]

mod ability;
mod club;
mod commands;
mod game_session;
mod human;
mod instance;
mod memory;
mod players;
mod protocol;
mod server;
mod upstream;

#[cfg(test)]
mod tests;

fn main() {
    server::run_bridge();
}
