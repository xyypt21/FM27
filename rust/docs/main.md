# `main.rs`

程序入口。这个文件不包含读取逻辑，只声明模块并启动 JSON 主循环。

## `#![cfg(windows)]`

整个 crate 只在 Windows 上编译。游戏读取依赖上游的 Windows 进程接口，其他平台上没有可执行的内容，所以直接不编译。

## 模块声明

```rust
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
```

模块按依赖方向排列：

- `session` 和 `upstream` 是最底层；
- `players`、`clubs` 建立在 `session` 上；
- `ability` 依赖 `players` 和 `session`；
- `human` 组合 `clubs`、`players` 和 `upstream`；
- `protocol` 依赖 `ability`、`human` 和 `session`；
- `bridge` 负责标准输入输出循环。

两个测试模块只在 `cargo test` 时编译。

## `main`

```rust
fn main() {
    bridge::run_bridge();
}
```

`main` 只启动桥。参数解析、游戏查找、响应格式和退出都由 `bridge` 负责；这样入口保持稳定，换协议或换启动方式时不需要改 `main.rs`。

## 测试

`main.rs` 本身没有测试。两个测试模块在文件底部按条件编译，具体内容见 [tests.md](tests.md) 和 [read_tests.md](read_tests.md)。
