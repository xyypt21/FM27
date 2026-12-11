# `main.rs`

程序入口。这个文件不包含读取逻辑，只负责声明模块、重新导出桥常用的内部项，然后启动 JSON 主循环。

## `#![cfg(windows)]`

整个 crate 只在 Windows 上编译。游戏读取依赖上游的 Windows 进程接口，其他平台上没有可执行的内容，所以直接不编译。

## 模块声明

```rust
mod bridge;
mod club;
mod command;
mod core;
mod handlers;
mod human;
mod players;
mod teams;
mod upstream;

#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod tests;
```

`bridge`、`command` 和 `handlers` 是 JSON 协议层；`core` 是共用基础层；`club`、`teams`、`players` 和 `human` 是读取层；`upstream` 是上游代码副本。两个测试模块只在 `cargo test` 时编译。

## crate 内重新导出

```rust
pub(crate) use core::{
    check_ability, check_age, connect, connect_writable, duplicate, game_status, read_u16,
    read_u32, read_u64, write_player_ability,
};
pub(crate) use fmlibre_core::Session;
pub(crate) use human::human_team_players;
pub(crate) use players::Player;
```

这些项分散在 `core`、`human`、`players` 和上游类型里，读取层和协议层都会用到。集中重新导出后，其他模块统一写 `use crate::{...}`，不必知道每个函数具体在哪个文件，也避免在多个文件重复写相同的 `use` 路径。

可见性仍然只有 `pub(crate)`，不会成为 crate 的公开 API。

## `main`

```rust
fn main() {
    bridge::run_bridge();
}
```

`main` 只启动桥。参数解析、游戏查找、响应格式和退出都由 `bridge` 负责；这样入口保持稳定，换协议或换启动方式时不需要改 `main.rs`。

## 测试

`main.rs` 本身没有测试。两个测试模块在文件底部按条件编译，具体内容见 [tests.md](tests.md) 和 [read_tests.md](read_tests.md)。
