# FM27 Rust

`rust/` 是一个 workspace，目前有四个 crate：

- `crates/fm27-bridge`：编译产物是 `fm27-bridge.exe`。从标准输入逐行读 JSON 请求，读取游戏内存并写回 CA，再把 JSON 响应写到标准输出。`main` 分支使用它；现在它只保留单实例锁和 JSON 协议。
- `crates/fm27-core`：纯规则层，负责配置、增长、阵容、Buy/Sell 和月份判断，不读游戏内存、不做 HTTP。
- `crates/fm27-game`：游戏读写层，负责连接进程、读取状态、展开名单和写回 CA。`fm27-bridge` 和 `fm27-app` 都通过它访问游戏。
- `crates/fm27-app`：编译产物是 `fm27-rs.exe`。纯 Rust 进程，内嵌 `page.html` 和 Pico CSS，提供本地网页和 `/api/state`、`/api/config`。`rust-only` 分支的最终入口。

## 构建与测试

在 `rust/` 目录：

```text
cargo build
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

桥的产物是 `rust/target/debug/fm27-bridge.exe`，纯 Rust 进程是 `rust/target/debug/fm27-rs.exe`。游戏必须先加载存档；两个进程启动时都会自动以只读方式连接，写 CA 时切成读写会话，写完再切回只读。`fm27-rs.exe` 启动后打开 <http://127.0.0.1:8765>。本地开发只构建 debug，release 只在打包或发布时使用。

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

## 游戏读写层

`fm27-game` 的模块：

| 文件 | 职责 |
| --- | --- |
| `session.rs` | `Game`：连接进程、读取状态、展开名单、写回 CA；`WriteResult` 保存批量结果。 |
| `memory.rs` | 定宽内存读写。不依赖本 crate 的其他模块。 |
| `ability.rs` | CA/PA/年龄校验和年龄计算。不访问内存。 |
| `upstream.rs` | 上游 `fmlibre-core` 私有代码的逐字副本，只把 `pub(crate)` 改成 `pub`。 |
| `club.rs` | 俱乐部和球队定位：训练经理 → 主控俱乐部 → 球队列表和关联球队。 |
| `players.rs` | 单个球员读取和 CA 写入。 |
| `human.rs` | 人类经理层聚合：合并球队、展开名单、重复检测。 |
| `tests.rs` | 不需要游戏的测试：重复检测、年龄计算、能力校验和位置映射。 |

`Game` 的接口：

```text
Game::connect()           只读会话
Game::connect_writable()  读写会话，只用于写 CA
status()                  Status
players()                 Vec<fm27_core::Player>
write_ca(&[CaChange])     WriteResult
```

## `fm27-app` 文件

路径都在 `crates/fm27-app/src/` 下。`assets/` 里是编译时嵌入的 `page.html` 和 `pico.css`。

| 文件 | 职责 |
| --- | --- |
| `main.rs` | 程序入口：占单实例锁，读取或创建 `fm27.json`，绑定端口，启动监视线程和 HTTP 服务。 |
| `controller.rs` | 月份状态机：等待读档、建立基线、换档重置和换月增长。 |
| `report.rs` | 用 `fm27-core` 的纯函数算出状态、增长计划、阵容、Buy 和 Sell。 |
| `state.rs` | 页面快照、当前配置、日志和 `fm27.json` 路径；快照 JSON 与旧的 Python 版本逐字段一致。 |
| `page.rs` | 把配置和快照填进内嵌模板；`$name` 占位符和 HTML 转义。 |
| `http.rs` | `GET /`、`GET /api/state`、`POST /api/config`，只监听 `127.0.0.1:8765`。 |
| `watch.rs` | 后台按 10 秒轮询游戏；换月时用读写会话写入 CA，写完恢复只读会话。 |
| `instance.rs` | 单实例锁：用临时目录里的锁文件挡住第二个 `fm27-rs`。 |

页面测试在 `tests/page.rs` 和 `tests/snapshot.rs`（和 Python 快照对拍），月份状态机在 `tests/controller.rs`，HTTP 测试在 `tests/http.rs`。

## `fm27-bridge` 文件

路径都在 `crates/fm27-bridge/src/` 下。桥只保留协议和主循环，游戏读写全部转给 `fm27-game`。

| 文件 | 职责 |
| --- | --- |
| `main.rs` | 程序入口。声明模块，然后调用 `server::run_bridge()`。 |
| `instance.rs` | 单实例锁：用临时目录里的锁文件挡住第二个桥。 |
| `protocol.rs` | 请求和响应的 JSON 形状、线上球员类型和到 `fm27-core` 的转换。 |
| `commands.rs` | 三个命令的实现：`status`、`players` 和 `write_ca`。 |
| `server.rs` | JSON 主循环和请求分发；写 CA 时切换读写会话。 |
| `tests.rs` | 协议测试，不需要游戏。 |

文档直接写在源码里：文件顶部用 `//!` 说明模块职责、流程和边界；函数、结构体和字段用 `///` 说明参数、返回值和失败行为；返回 `Result` 的函数另有 `# Errors` 段列出失败条件。生成并打开：

```text
cargo doc --document-private-items --no-deps --open
```

入口页是 `target/doc/fm27_app/index.html`、`target/doc/fm27_game/index.html` 和 `target/doc/fm27_bridge/index.html`，各模块的说明在左侧导航里。`--document-private-items` 对 `fm27-game` 和 `fm27-bridge` 是必需的，因为 crate 内部项大多是 `pub(crate)`。

## 依赖顺序

模块之间的 `use` 关系是单向的：

```text
fm27-app
  main.rs
    ├─ instance.rs            单实例锁
    ├─ watch.rs                后台轮询、月份判断和写入
    │    ├─ controller.rs      月份状态机
    │    ├─ fm27_game::Game
    │    └─ report.rs          规则层组合
    └─ http.rs                 页面、快照和配置
         └─ state.rs           快照、配置和日志
              └─ page.rs       模板渲染

fm27-bridge
  main.rs
    └─ server.rs                 主循环和分发
         ├─ instance.rs          单实例锁
         ├─ protocol.rs          请求/响应 JSON
         └─ commands.rs          三个命令
              └─ fm27_game::Game

fm27-game
  session.rs
    ├─ human.rs                俱乐部 → 球队 → 球员聚合
    │    ├─ club.rs
    │    └─ players.rs
    └─ players.rs

club.rs    ──► memory.rs, upstream.rs
players.rs ──► memory.rs, ability.rs
```

`memory.rs` 和 `ability.rs` 不依赖本 crate 的其他模块，是最底层的读写和校验。`club.rs` 在 `memory.rs` 之上定位俱乐部和球队。`players.rs` 把内存读写、能力校验和年龄计算组合成单个球员。`human.rs` 再组合俱乐部、球队和球员，负责聚合和重复检测。`session.rs` 是 `fm27-game` 的唯一对外入口。`fm27-app` 的 `report.rs` 组合规则层，`state.rs` 保存快照和配置，`page.rs` 渲染页面，`http.rs` 处理请求，`watch.rs` 驱动轮询。`fm27-bridge` 的 `protocol.rs` 定义 JSON 形状，`commands.rs` 转给 `Game`，`instance.rs` 限制单实例，`server.rs` 负责主循环和会话切换；`upstream.rs` 只被 `club.rs` 和 `human.rs` 使用。

推荐按下面的顺序阅读：

1. `fm27-app/src/main.rs`、`watch.rs`、`controller.rs`：进程启动、轮询和月份状态机；
2. `fm27-game/src/session.rs`：连接、状态、名单和写入的总入口；
3. `fm27-game/src/memory.rs`、`ability.rs`：读写原语和数值规则；
4. `fm27-game/src/club.rs`、`players.rs`、`human.rs`：俱乐部 → 球队 → 球员的展开；
5. `fm27-app/src/report.rs`、`state.rs`、`page.rs`、`http.rs`：规则组合、快照、页面和 HTTP；
6. `fm27-bridge/src/protocol.rs`、`commands.rs`：协议和命令；
7. `fm27-bridge/src/instance.rs`、`server.rs`：单实例锁、主循环和会话切换；
8. `fm27-game/src/upstream.rs`：上游副本；
9. 各 crate 的 `tests.rs` 和 `tests/`：不需要游戏的测试。

## 边界

- `fm27-game` 只负责定向读取和 CA 写入，不计算增长规则，也不判断月份；规则在 `fm27-core`（以及 `main` 分支的 Python 端）；
- `fm27-app` 是纯 Rust 入口：单实例锁 + 本地 HTTP，月份监视和 CA 写入都在本进程里完成；`/api/state` 形状和 Python 版本一致；
- 桥进程用临时目录里的锁文件限制单实例，第二个实例不连接游戏；
- Python 通过一行一个 JSON 调用桥，协议见 [crates/fm27-bridge/src/protocol.rs](crates/fm27-bridge/src/protocol.rs)；
- 读取只沿游戏自己的指针走，不扫描俱乐部总表、球员总表或插件内存；
- 不读取用不到的字段，避免为无关数据承担失败风险。
