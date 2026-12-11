//! FM27 的常驻 JSON 桥：从标准输入逐行读请求，向标准输出逐行写响应。
//!
//! 每个请求是一个 JSON 对象，用 `cmd` 选择操作：
//!
//! ```text
//! {"cmd":"status"}
//! {"cmd":"players"}
//! {"cmd":"write_ca","changes":[{"player":{...},"new_ca":102}]}
//! ```
//!
//! 启动时自动建立只读会话；`write_ca` 在写入前换成读写会话，写完再切回只读。
//! 关闭标准输入时退出。会话只存在于本进程内，游戏退出或读档后需要重启桥进程。
//!
//! 模块按依赖方向排列：`ability` 是最底层，`players` 依赖它，`human` 再组合俱乐部、
//! 球队和球员，`bridge` 负责连接、协议和进程循环。
//!
//! 构建 rustdoc：
//!
//! ```text
//! cargo doc --document-private-items --no-deps --open
//! ```

#![cfg(windows)]

mod ability;
mod bridge;
mod human;
mod players;
mod upstream;

#[cfg(test)]
mod tests;

fn main() {
    bridge::run_bridge();
}
