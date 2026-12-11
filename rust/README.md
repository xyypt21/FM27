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
| `main.rs` | 程序入口。声明所有模块，重新导出桥共用的小工具，然后调用 `bridge::run_bridge()`。 |
| `bridge.rs` | JSON 桥主循环。按行读请求、分发给 `handlers`、封装 `{"ok":...}` 响应；写入前把只读会话换成读写会话。 |
| `command.rs` | 请求类型。用 `cmd` 字段反序列化 `status`、`players`、`write_ca`，并定义一次 CA 写入的 `CaChange`。 |
| `handlers.rs` | 三个命令的处理。`status` 返回日期和存档数，`players` 返回主控球队球员，`write_ca` 逐条写 CA 并汇总成功与失败。 |
| `core.rs` | 共用基础层。连接游戏、读取日期和存档数、固定宽度读写、范围校验、CA 写入和重复检测。 |
| `club.rs` | 从训练经理的 keeper 列表找到人类经理控制的俱乐部，并校验 `db::CLUB` 类名。 |
| `teams.rs` | 读取俱乐部的球队列表和关联球队，校验 `db::TEAM` 类名；`Team` 只保存球队地址。 |
| `players.rs` | 单个球员对象 → `Player`。按 RTTI 类名选人员区块偏移，读取姓名、UID、年龄、CA、PA，并计算年龄。 |
| `human.rs` | 把俱乐部、球队和球员连起来：`managed_teams` 合并主控球队，`human_team_players` 遍历球队读完整名单。 |
| `upstream.rs` | 上游 `fmlibre-core` 私有代码的逐字副本，只把 `pub(crate)` 改成 `pub`；不包含本仓库的业务逻辑。 |
| `tests.rs` | 协议测试。覆盖 `Command` 解析、非法请求、未连接时的 `status` 和 `players`。 |
| `read_tests.rs` | 读取与写入公共逻辑的测试。覆盖重复检测、年龄计算、CA/PA 范围校验。 |

每个文件的详细说明在 [docs/README.md](docs/README.md)。

## 依赖顺序

模块之间的 `use` 关系：

```text
main.rs
  └─ bridge.rs
       ├─ command.rs ──► players.rs
       ├─ handlers.rs
       │    ├─ command.rs
       │    ├─ core.rs
       │    └─ human.rs
       └─ core.rs

handlers.rs
  ├─ command.rs
  ├─ core.rs
  └─ human.rs

human.rs
  ├─ club.rs ──► core.rs
  ├─ teams.rs ──► upstream.rs
  ├─ players.rs ──► core.rs
  ├─ upstream.rs
  └─ core.rs

core.rs ⇄ players.rs
upstream.rs ──► fmlibre-*
```

严格来说只有 `core.rs` 和 `players.rs` 互相引用：

- `core.rs` 在 `write_player_ability` 里需要 `players::Player`；
- `players.rs` 需要 `core.rs` 的 `read_u16`、`read_u32`、`read_u64`、`check_age` 和 `check_ability`。

推荐按下面的顺序阅读：

1. `main.rs`：先看入口和模块清单；
2. `bridge.rs`：理解 JSON 主循环和会话切换；
3. `command.rs`、`handlers.rs`：看请求如何变成三个操作；
4. `human.rs`：看主控球队和球员的整体流程；
5. `club.rs`、`teams.rs`、`players.rs`：看每一层如何读游戏对象；
6. `core.rs`：看连接、底层读取和 CA 写入；
7. `upstream.rs`：最后看上游副本，它只提供 `PointerList`；
8. `tests.rs`、`read_tests.rs`：了解哪些逻辑不需要游戏就能验证。

## 边界

- Rust 只负责定向读取和 CA 写入，不计算增长规则，也不判断月份；
- Python 通过一行一个 JSON 调用桥，协议见 [docs/bridge.md](docs/bridge.md)；
- 读取只沿游戏自己的指针走，不扫描俱乐部总表、球员总表或插件内存；
- 不读取用不到的字段，避免为无关数据承担失败风险。
