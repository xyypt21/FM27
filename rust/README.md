# FM27 Rust

`rust/` 是一个 workspace，目前有两个 crate：

- `crates/fm27-bridge`：编译产物是 `fm27-bridge.exe`。从标准输入逐行读 JSON 请求，读取游戏内存并写回 CA，再把 JSON 响应写到标准输出。`main` 分支使用它。
- `crates/fm27-core`：纯规则层，负责配置、增长、阵容、Buy/Sell 和月份判断，不读游戏内存、不做 HTTP。`rust-only` 分支正在把 Python 的规则搬到这里。

## 构建与测试

在 `rust/` 目录：

```text
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
```

桥的产物是 `rust/target/debug/fm27-bridge.exe`。游戏必须先加载存档；桥启动时会自动以只读方式连接，执行 `write_ca` 时切成读写会话，写完再切回只读。

## 规则层

`fm27-core` 的模块：

| 文件 | 职责 |
| --- | --- |
| `config.rs` | 默认值、参数校验、阵型和 `fm27.json` 读写。 |
| `growth.rs` | 年龄档上限、EPA、ECA 和增长计划。 |
| `lineup.rs` | 阵容表、Buy 顺序和 Sell 候选。 |
| `monitor.rs` | 读档判断、月份前进和存档切换。 |
| `model.rs` | `Status`、`Player`、`CaChange` 和租借方向。 |

规则测试分两层：`tests/rules.rs` 是 Python 单元测试的逐项移植，`tests/golden.rs` 读取 `tests/fixtures/golden.json`，和 Python 实现对拍。fixture 由 `python/tools/make_golden.py` 生成，其中包含默认和自定义两组合成数据，以及 `roster.json` 里的一份真实数据分布：

```text
python python/tools/capture_fixture.py   # 需要运行中的游戏，UID/姓名/地址会匿名化
python python/tools/make_golden.py
```

## `fm27-bridge` 文件

模块按职责拆分，不按行数拆分；路径都在 `crates/fm27-bridge/src/` 下。

| 文件 | 职责 |
| --- | --- |
| `main.rs` | 程序入口。声明模块，然后调用 `server::run_bridge()`。 |
| `memory.rs` | 定宽内存读写。不依赖本 crate 的其他模块。 |
| `ability.rs` | CA/PA/年龄校验和年龄计算。不访问内存。 |
| `upstream.rs` | 上游 `fmlibre-core` 私有代码的逐字副本，只把 `pub(crate)` 改成 `pub`。 |
| `club.rs` | 俱乐部和球队定位：训练经理 → 主控俱乐部 → 球队列表和关联球队。 |
| `players.rs` | 单个球员读取和 CA 写入。 |
| `human.rs` | 人类经理层聚合：合并球队、展开名单、重复检测。 |
| `instance.rs` | 单实例锁：用临时目录里的锁文件挡住第二个桥。 |
| `protocol.rs` | 请求和响应的 JSON 形状、解析和编码。 |
| `game_session.rs` | 查找并连接游戏进程，建立只读或读写会话。 |
| `commands.rs` | 三个命令的实现：`status` 读取日期和存档数，`players` 和 `write_ca` 处理球员。 |
| `server.rs` | JSON 主循环和请求分发。 |
| `tests.rs` | 不需要游戏的测试。覆盖协议解析、非法请求、重复检测、年龄计算、能力校验和位置映射。 |

文档直接写在源码里：文件顶部用 `//!` 说明模块职责、流程和边界；函数、结构体和字段用 `///` 说明参数、返回值和失败行为；返回 `Result` 的函数另有 `# Errors` 段列出失败条件。生成并打开：

```text
cargo doc --document-private-items --no-deps --open
```

入口页是 `target/doc/fm27_bridge/index.html`，各模块的说明在左侧导航里。`--document-private-items` 是必需的，因为 crate 内部项大多是 `pub(crate)`。

## 依赖顺序

模块之间的 `use` 关系是单向的：

```text
main.rs
  └─ server.rs                 主循环和分发
       ├─ instance.rs          单实例锁
       ├─ game_session.rs      连接与游戏状态
       ├─ protocol.rs          请求/响应 JSON
       └─ commands.rs          三个命令
            ├─ human.rs        俱乐部 → 球队 → 球员聚合
            │    ├─ club.rs
            │    └─ players.rs
            └─ players.rs

club.rs    ──► memory.rs, upstream.rs
players.rs ──► memory.rs, ability.rs
```

`memory.rs` 和 `ability.rs` 不依赖本 crate 的其他模块，是最底层的读写和校验。`club.rs` 在 `memory.rs` 之上定位俱乐部和球队。`players.rs` 把内存读写、能力校验和年龄计算组合成单个球员。`human.rs` 再组合俱乐部、球队和球员，负责聚合和重复检测。`protocol.rs` 定义 JSON 形状，`game_session.rs` 负责连接，`commands.rs` 实现命令，`instance.rs` 限制单实例，`server.rs` 负责主循环和会话切换。`upstream.rs` 只被 `club.rs` 和 `human.rs` 使用。

推荐按下面的顺序阅读：

1. `main.rs`：入口和模块清单；
2. `memory.rs`、`ability.rs`：读写原语和数值规则；
3. `club.rs`、`players.rs`、`human.rs`：俱乐部 → 球队 → 球员的展开；
4. `protocol.rs`、`game_session.rs`、`commands.rs`：协议、连接和命令；
5. `instance.rs`、`server.rs`：单实例锁、主循环和分发；
6. `upstream.rs`：上游副本；
7. `tests.rs`：不需要游戏的测试。

## 边界

- `fm27-bridge` 只负责定向读取和 CA 写入，不计算增长规则，也不判断月份；规则在 `fm27-core`（以及 `main` 分支的 Python 端）；
- 桥进程用临时目录里的锁文件限制单实例，第二个实例不连接游戏；
- Python 通过一行一个 JSON 调用桥，协议见 [crates/fm27-bridge/src/protocol.rs](crates/fm27-bridge/src/protocol.rs)；
- 读取只沿游戏自己的指针走，不扫描俱乐部总表、球员总表或插件内存；
- 不读取用不到的字段，避免为无关数据承担失败风险。
