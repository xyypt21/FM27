//! 启动 JSON 桥：从标准输入读命令，向标准输出写响应。
//!
//! 模块按依赖方向排列：`session` 是最底层，`ability`、`players`、`clubs` 和 `human`
//! 建立在它之上，`protocol` 负责请求和响应，`bridge` 负责进程循环。

#![cfg(windows)]

mod ability;
mod bridge;
mod clubs;
mod human;
mod players;
mod protocol;
mod session;
mod upstream;

#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod tests;

fn main() {
    bridge::run_bridge();
}
