# Rust 代码文档

本目录按文件说明 `rust/src` 的实现。整体结构、构建方式和依赖顺序见 [../README.md](../README.md)。

| 源文件 | 文档 | 具体作用 |
| --- | --- | --- |
| `main.rs` | [main.md](main.md) | 程序入口和模块声明 |
| `bridge.rs` | [bridge.md](bridge.md) | JSON 主循环、命令分发和会话切换 |
| `protocol.rs` | [protocol.md](protocol.md) | 请求类型、三个命令和统一响应 |
| `session.rs` | [session.md](session.md) | 连接、游戏状态和底层内存读写 |
| `ability.rs` | [ability.md](ability.md) | CA/PA/年龄校验、年龄计算和 CA 写入 |
| `clubs.rs` | [clubs.md](clubs.md) | 训练经理 → 俱乐部 → 球队 |
| `players.rs` | [players.md](players.md) | 单个球员对象 → `Player` |
| `human.rs` | [human.md](human.md) | 主控俱乐部和关联球队 → 球队和球员 |
| `upstream.rs` | [upstream.md](upstream.md) | 上游私有代码的逐字副本、来源与维护检查 |
| `tests.rs` | [tests.md](tests.md) | 协议解析和未连接状态的测试 |
| `read_tests.rs` | [read_tests.md](read_tests.md) | 重复检测、年龄计算和能力校验的测试 |

## 依赖顺序

```text
main
  └─ bridge
       ├─ protocol
       │    ├─ ability ──► players ──► session
       │    │              └─────────► session
       │    ├─ human
       │    │    ├─ clubs ──► session
       │    │    ├─ players ──► session
       │    │    └─ upstream
       │    └─ session
       └─ session
```

`session` 和 `upstream` 是最底层，不依赖本 crate 的其他模块。`clubs`、`players` 只依赖 `session`；`human` 组合它们；`ability` 依赖 `players` 和 `session`；`protocol` 再依赖 `ability`、`human` 和 `session`；`bridge` 只做进程循环。没有循环依赖。

## 阅读顺序

1. [main.md](main.md)
2. [bridge.md](bridge.md)
3. [protocol.md](protocol.md)
4. [session.md](session.md)
5. [players.md](players.md)
6. [ability.md](ability.md)
7. [clubs.md](clubs.md)、[human.md](human.md)
8. [upstream.md](upstream.md)
9. [tests.md](tests.md)、[read_tests.md](read_tests.md)

## 测试

不需要游戏的单元测试都在 `src/` 下，由 `cargo test` 运行：

```text
src/tests.rs        协议和未连接状态
src/read_tests.rs   重复检测、年龄计算和能力校验
```

真正读取游戏和写回 CA 仍需要 FM27 正在运行。
