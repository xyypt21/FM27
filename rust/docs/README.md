# Rust 代码文档

本目录按文件说明 `rust/src` 的实现。整体结构、构建方式和依赖顺序见 [../README.md](../README.md)。

| 源文件 | 文档 | 具体作用 |
| --- | --- | --- |
| `main.rs` | [main.md](main.md) | 程序入口、模块声明和 crate 内重新导出 |
| `bridge.rs` | [bridge.md](bridge.md) | JSON 主循环、命令分发、响应封装和会话切换 |
| `command.rs` | [command.md](command.md) | `status`、`players`、`write_ca` 请求类型 |
| `handlers.rs` | [handlers.md](handlers.md) | 三个命令的数据读取、写入和响应构造 |
| `core.rs` | [core.md](core.md) | 连接、状态、底层读写、范围校验、CA 写入和重复检测 |
| `club.rs` | [club.md](club.md) | 训练经理 → 人类经理控制的俱乐部 |
| `teams.rs` | [teams.md](teams.md) | 球队类型、俱乐部球队列表和关联球队 |
| `players.rs` | [players.md](players.md) | 单个球员对象 → 姓名、年龄、CA、PA |
| `human.rs` | [human.md](human.md) | 主控俱乐部和关联球队 → 球队和球员 |
| `upstream.rs` | [upstream.md](upstream.md) | 上游私有代码的逐字副本、来源与维护检查 |
| `tests.rs` | [tests.md](tests.md) | 协议解析和未连接状态的测试 |
| `read_tests.rs` | [read_tests.md](read_tests.md) | 重复检测、年龄计算和能力校验的测试 |

## 依赖顺序

```text
main
  └─ bridge
       ├─ command ──► players
       ├─ handlers
       │    ├─ command
       │    ├─ core
       │    └─ human
       └─ core

human
  ├─ club ──► core
  ├─ teams ──► upstream
  ├─ players ──► core
  ├─ upstream
  └─ core

core ⇄ players
upstream ──► fmlibre-core / fmlibre-mem
```

`core` 与 `players` 是唯一一组互相引用：`core` 写 CA 时需要 `Player` 类型，`players` 读字段时需要 `core` 的底层读取和校验函数。其余依赖都是单向的。

## 阅读顺序

1. [main.md](main.md)
2. [bridge.md](bridge.md)
3. [command.md](command.md)、[handlers.md](handlers.md)
4. [human.md](human.md)
5. [club.md](club.md)、[teams.md](teams.md)、[players.md](players.md)
6. [core.md](core.md)
7. [upstream.md](upstream.md)
8. [tests.md](tests.md)、[read_tests.md](read_tests.md)

## 测试

不需要游戏的单元测试都在 `src/` 下，由 `cargo test` 运行：

```text
src/tests.rs        协议和未连接状态
src/read_tests.rs   重复检测、年龄计算和能力校验
```

真正读取游戏和写回 CA 仍需要 FM27 正在运行。
