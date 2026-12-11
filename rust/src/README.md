# Rust 代码文档

`src/` 按文件说明实现。每个源文件旁边的 `.md` 会作为该模块的 rustdoc 文档显示；`main.rs` 另外还用 `main.md` 补充入口说明。整体结构、构建方式和依赖顺序见 `rust/README.md`。

| 源文件 | 文档 | 具体作用 |
| --- | --- | --- |
| `main.rs` | [main](crate) | 程序入口和模块声明 |
| `bridge.rs` | [bridge.rs](crate::bridge) | 连接、游戏状态、请求类型、三个命令和 JSON 主循环 |
| `ability.rs` | [ability.rs](crate::ability) | 内存读写、CA/PA 和年龄校验、年龄计算 |
| `players.rs` | [players.rs](crate::players) | 球员读取和 CA 写入 |
| `human.rs` | [human.rs](crate::human) | 训练经理 → 俱乐部 → 球队 → 球员 |
| `upstream.rs` | [upstream.rs](crate::upstream) | 上游私有代码的逐字副本、来源与维护检查 |
| `tests.rs` | [tests.rs](crate::tests) | 协议、重复检测、年龄计算和能力校验的测试 |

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

1. [main](crate)
2. [bridge.rs](crate::bridge)
3. [ability.rs](crate::ability)
4. [players.rs](crate::players)
5. [human.rs](crate::human)
6. [upstream.rs](crate::upstream)
7. [tests.rs](crate::tests)

## 测试

不需要游戏的单元测试都在 `src/` 下，由 `cargo test` 运行：

```text
src/tests.rs   协议、重复检测、年龄计算和能力校验
```

真正读取游戏和写回 CA 仍需要 FM27 正在运行。
