# FM27 Rust

`rust/` 是一个单独的 Rust crate，编译产物是 `fm27-bridge.exe`。它从标准输入逐行读 JSON 请求，读取游戏内存并写回 CA，再把 JSON 响应写到标准输出。增长规则和月份监视在 Python 端，不在这里。

## 构建与测试

在 `rust/` 目录：

```text
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
```

产物是 `rust/target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥启动时会自动以只读方式连接，执行 `write_ca` 时切成读写会话，写完再切回只读。

## `src` 文件

| 文件 | 作用 |
| --- | --- |
| `main.rs` | 程序入口。声明模块，然后调用 `bridge::run_bridge()`。 |
| `bridge.rs` | 连接游戏、读取游戏状态、定义请求类型、处理三个命令，并运行 JSON 主循环。写入前换成读写会话，写完再切回只读。 |
| `ability.rs` | 底层内存读写、CA/PA/年龄校验和年龄计算。不依赖本 crate 的其他模块。 |
| `players.rs` | 球员层。读取单个球员，写回 CA。 |
| `human.rs` | 人类经理层。从训练经理找到主控俱乐部，合并球队和关联球队，再遍历名单读出球员。 |
| `upstream.rs` | 上游 `fmlibre-core` 私有代码的逐字副本，只把 `pub(crate)` 改成 `pub`。 |
| `tests.rs` | 不需要游戏的测试。覆盖协议解析、非法请求、重复检测、年龄计算和能力校验。 |

文档直接写在源码里：文件顶部用 `//!` 说明模块职责、流程和边界，函数、结构体和字段用 `///` 说明参数、返回值和失败行为。生成并打开：

```text
cargo doc --document-private-items --no-deps --open
```

入口页是 `target/doc/fm27_bridge/index.html`，各模块的说明在左侧导航里。`--document-private-items` 是必需的，因为 crate 内部项大多是 `pub(crate)`。

## 依赖顺序

模块之间的 `use` 关系是单向的：

```text
main.rs
  └─ bridge.rs
       ├─ players.rs
       │    └─ ability.rs
       └─ human.rs
            ├─ players.rs ──► ability.rs
            └─ upstream.rs
```

`ability.rs` 不依赖本 crate 的其他模块，是最底层的读写和校验。`players.rs` 在它之上读取单个球员并写回 CA。`human.rs` 再组合俱乐部、球队和球员。`bridge.rs` 依赖 `players.rs` 和 `human.rs`，负责连接、协议和进程循环。`upstream.rs` 只被 `human.rs` 使用。

推荐按下面的顺序阅读：

1. `main.rs`：入口和模块清单；
2. `bridge.rs`：连接、游戏状态、协议和主循环；
3. `ability.rs`：内存读写、校验和年龄计算；
4. `players.rs`：球员读取和 CA 写入；
5. `human.rs`：俱乐部 → 球队 → 球员的展开；
6. `upstream.rs`：上游副本；
7. `tests.rs`：不需要游戏的测试。

## 边界

- Rust 只负责定向读取和 CA 写入，不计算增长规则，也不判断月份；
- Python 通过一行一个 JSON 调用桥，协议见 [src/bridge.rs](src/bridge.rs)；
- 读取只沿游戏自己的指针走，不扫描俱乐部总表、球员总表或插件内存；
- 不读取用不到的字段，避免为无关数据承担失败风险。
