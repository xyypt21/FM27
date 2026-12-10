//! 启动 JSON 桥：从标准输入读命令，向标准输出写响应。

#![cfg(windows)]

fn main() {
    fm27_read::run_bridge();
}
