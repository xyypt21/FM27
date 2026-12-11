# FM27 Rust

`rust/` 是一个单独的 Rust crate，编译产物是 `fm27-bridge.exe`。它从标准输入逐行读 JSON 请求，读取游戏内存并写回 CA，再把 JSON 响应写到标准输出。增长规则和月份监视在 Python 端，不在这里。

## 构建与测试

在 `rust/` 目录：

```text
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
```

产物是 `rust/target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥启动时会自动以只读方式连接，执行 `write_ca` 时再切换成读写会话。

## `src` 文件

| 文件 | 作用 |
| --- | --- |
| `main.rs` | 程序入口。声明模块，然后调用 `bridge::run_bridge()`。 |
| `bridge.rs` | JSON 桥主循环。按行读请求、交给 `protocol` 处理、写回响应；写入前把只读会话换成读写会话。 |
| `protocol.rs` | 协议层。定义 `Command` 和 `CaChange`，实现 `status`、`players`、`write_ca`，并封装统一响应。 |
| `session.rs` | 连接游戏、读取游戏日期和存档数，以及固定宽度的内存读写。 |
| `ability.rs` | CA/PA/年龄校验、年龄计算和 CA 写入。 |
| `clubs.rs` | 从训练经理找到主控俱乐部，读取俱乐部的球队列表和关联球队。 |
| `players.rs` | 单个球员对象 → `Player`：RTTI 类名、姓名、UID、年龄、CA、PA。 |
| `human.rs` | 把俱乐部、球队和球员连起来：`managed_teams` 和 `human_team_players`，以及重复检测。 |
| `upstream.rs` | 上游 `fmlibre-core` 私有代码的逐字副本，只把 `pub(crate)` 改成 `pub`。 |
| `tests.rs` | 协议测试。覆盖命令解析、非法请求和未连接状态。 |
| `read_tests.rs` | 读取与写入公共逻辑的测试。覆盖重复检测、年龄计算和能力校验。 |

每个文件的详细说明在 [docs/README.md](docs/README.md)。

## 依赖顺序

模块之间的 `use` 关系是单向的：

```text
main.rs
  └─ bridge.rs
       ├─ protocol.rs
       │    ├─ ability.rs
       │    │    ├─ players.rs ──► session.rs
       │    │    └─ session.rs
       │    ├─ human.rs
       │    │    ├─ clubs.rs ──► session.rs
       │    │    ├─ players.rs ──► session.rs
       │    │    └─ upstream.rs
       │    └─ session.rs
       └─ session.rs

human.rs
  ├─ clubs.rs ──► session.rs
  ├─ players.rs ──► session.rs
  └─ upstream.rs
```

`session.rs` 和 `upstream.rs` 不依赖本 crate 的其他模块，是最底层。`clubs.rs`、`players.rs` 只依赖 `session.rs`；`human.rs` 再组合它们；`ability.rs` 依赖 `players.rs` 和 `session.rs`；`protocol.rs` 依赖 `ability.rs`、`human.rs` 和 `session.rs`；`bridge.rs` 只做进程循环。

推荐按下面的顺序阅读：

1. `main.rs`：入口和模块清单；
2. `bridge.rs`：JSON 主循环和会话切换；
3. `protocol.rs`：请求类型和三个命令；
4. `session.rs`：连接、状态和底层读写；
5. `players.rs`：单个球员如何读取；
6. `ability.rs`：年龄、CA/PA 校验和 CA 写入；
7. `clubs.rs`、`human.rs`：俱乐部 → 球队 → 球员的展开；
8. `upstream.rs`：上游副本；
9. `tests.rs`、`read_tests.rs`：不需要游戏的测试。

## 边界

- Rust 只负责定向读取和 CA 写入，不计算增长规则，也不判断月份；
- Python 通过一行一个 JSON 调用桥，协议见 [docs/bridge.md](docs/bridge.md)；
- 读取只沿游戏自己的指针走，不扫描俱乐部总表、球员总表或插件内存；
- 不读取用不到的字段，避免为无关数据承担失败风险。
