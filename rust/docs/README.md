# Rust 代码文档

本目录按文件说明 `rust/src` 的实现。整体结构、构建方式和依赖顺序见 [../README.md](../README.md)。

| 源文件 | 文档 | 具体作用 |
| --- | --- | --- |
| `main.rs` | [main.md](main.md) | 程序入口和模块声明 |
| `bridge.rs` | [bridge.md](bridge.md) | 连接、游戏状态、请求类型、三个命令和 JSON 主循环 |
| `ability.rs` | [ability.md](ability.md) | 内存读写、CA/PA 和年龄校验、年龄计算 |
| `players.rs` | [players.md](players.md) | 球员读取和 CA 写入 |
| `human.rs` | [human.md](human.md) | 训练经理 → 俱乐部 → 球队 → 球员 |
| `upstream.rs` | [upstream.md](upstream.md) | 上游私有代码的逐字副本、来源与维护检查 |
| `tests.rs` | [tests.md](tests.md) | 协议、重复检测、年龄计算和能力校验的测试 |

## 依赖顺序

```text
main
  └─ bridge
       ├─ players
       │    └─ ability
       └─ human
            ├─ players ──► ability
            └─ upstream
```

`ability` 不依赖本 crate 的其他模块，是最底层的读写和校验。`players` 在它之上读取单个球员并写回 CA。`human` 组合俱乐部、球队和球员。`bridge` 依赖 `players` 和 `human`，负责连接、协议和进程循环。`upstream` 只被 `human` 使用。没有循环依赖。

## 阅读顺序

1. [main.md](main.md)
2. [bridge.md](bridge.md)
3. [ability.md](ability.md)
4. [players.md](players.md)
5. [human.md](human.md)
6. [upstream.md](upstream.md)
7. [tests.md](tests.md)

## 测试

不需要游戏的单元测试都在 `src/` 下，由 `cargo test` 运行：

```text
src/tests.rs   协议、重复检测、年龄计算和能力校验
```

真正读取游戏和写回 CA 仍需要 FM27 正在运行。
