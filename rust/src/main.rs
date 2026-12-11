//! 启动 JSON 桥：从标准输入读命令，向标准输出写响应。
//!
//! 模块按依赖方向排列：`ability` 和 `players` 是最底层，`human` 建立在它们之上，
//! `bridge` 负责连接、协议和进程循环。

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
