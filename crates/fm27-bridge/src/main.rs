//! 启动 JSON 桥：从标准输入读命令，向标准输出写响应。

#![cfg(windows)]

mod bridge;
mod command;
mod handlers;

#[cfg(test)]
mod tests;

fn main() {
    bridge::run_bridge();
}
