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
//! 游戏读写由 `fm27-game` 提供，桥只保留单实例锁、JSON 形状、三个命令和主循环。
//!
//! 构建 rustdoc：
//!
//! ```text
//! cargo doc --document-private-items --no-deps --open
//! ```

#![cfg(windows)]

mod commands;
mod instance;
mod protocol;
mod server;

#[cfg(test)]
mod tests;

fn main() {
    server::run_bridge();
}
