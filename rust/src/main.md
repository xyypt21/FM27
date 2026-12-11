# `main.rs`

程序入口。这个文件不包含读取逻辑，只声明模块并启动 JSON 主循环。

## `#![cfg(windows)]`

整个 crate 只在 Windows 上编译。游戏读取依赖上游的 Windows 进程接口，其他平台上没有可执行的内容，所以直接不编译。

## 模块声明

```rust,ignore
mod ability;
mod bridge;
mod human;
mod players;
mod upstream;

#[cfg(any(test, doc))]
mod tests;
```

模块按依赖方向排列：

- `ability` 是最底层；
- `players` 依赖 `ability`；
- `human` 依赖 `players`、`ability` 和 `upstream`；
- `bridge` 依赖 `players` 和 `human`，负责连接、协议和标准输入输出循环。

测试模块在 `cargo test` 和 `cargo doc` 时编译；后者用来显示 `tests.md` 的内容。

## `main`

```rust,ignore
fn main() {
    bridge::run_bridge();
}
```

`main` 只启动桥。参数解析、游戏查找、响应格式和退出都由 `bridge` 负责；这样入口保持稳定，换协议或换启动方式时不需要改 `main.rs`。

## 测试

`main.rs` 本身没有测试。测试模块在文件底部按条件编译，具体内容见 [tests.rs](crate::tests)。
