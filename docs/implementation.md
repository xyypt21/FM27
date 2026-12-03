# 改动清单与文件说明

本仓库通过 Cargo git 依赖引用本地维护的上游分支 `D:\My\git\FMLibreEditor` 的 `develop`。该分支基于上游 revision `eb17f8f06007a570e550401358f6fa331bfb7610`，只额外把 `PointerList` 改为公开，补丁不提交给上游。所有游戏读取都通过 `fmlibre-core` 的公开 API 完成。没有修改任何内存偏移常量，也没有新增写接口。

## 改了哪些东西

| 类别 | 内容 |
| --- | --- |
| 新 crate | `crates/fm27-growth-model`：增长、年龄、ACA/APA、阵型与出售规则 |
| 新 crate | `crates/fm27-game-read`：受控俱乐部、球队、球员与已同意转会的定向读取 |
| 新 crate | `crates/fm27-growth-gui`：增长窗口、监听线程 |
| 新 crate | `crates/fm27-squad-gui`：阵容窗口、定时读取线程 |
| 工作区配置 | 根 `Cargo.toml` 定义 workspace、上游 git 依赖、`eframe`、`[profile.dev]` |
| 发布 | `growth-release.yml` 构建并发布两个 growth exe |
| 文档 | 本仓库 `README.md` 与 `docs/` |
| 依赖锁 | `Cargo.lock` 固定本地 `develop` 的提交与全部依赖 |

## 文件清单

```text
.github/workflows/growth-release.yml     两个 exe 的检查、构建与发布
Cargo.toml                                workspace、上游 git 依赖与 eframe
crates/fm27-growth-model/                 规则层：settings / date / squad
crates/fm27-game-read/                    读取层：lib / player / club
crates/fm27-growth-gui/                   增长窗口：growth / main / worker
crates/fm27-squad-gui/                    阵容窗口：main / worker
crates/*/src/*/tests.rs                    各模块的单元测试，与实现分开存放
README.md / docs/*                       文档
```

## 共享规则 crate：`crates/fm27-growth-model`

两个窗口共用同一份规则，避免增长窗口和阵容窗口各算一套。它不读内存、不开窗口，测试可以不启动游戏。

```toml
chrono         年龄的日历计算
serde          设置 JSON
serde_json     设置文件读写
```

| 文件 | 内容 |
| --- | --- |
| `settings.rs` | `CapRule`、`GrowthSettings`、`validate`、`month_key`、`growth_cap`、`growth_target`、设置与阵型文件读写 |
| `date.rs` | `Ymd` 与 `age_tenths_on`，用生日和游戏日期算 `岁 + 十分位` |
| `squad.rs` | ACA/APA、阵型解析与计数互转、深度配额、选人、地板/覆盖、出售规则 |

`GrowthSettings` 在原来的 `monthly_gain`、`max_age`、`cap` 之外新增：

```text
apa_shortfall_years   默认 2.0，APA 最多预测多少年
aca_growth_years      默认 0.5，ACA 现在展示多少年
sell_age              薄弱球员的出售年龄；为空时使用 max_age - apa_shortfall_years
formation             默认阵型文本；可写 0，合计 11，全部 15 个位置都会显示
```

增长设置由两个窗口共享，`update_settings` 会先读回最新文件再改自己的字段，所以同时打开不会互相覆盖。阵型则单独存放在 `formation.json`，由阵容窗口在退出时保存。

## 共享读取 crate：`crates/fm27-game-read`

`fmlibre-core` 不再包含 growth 专用读取。`fm27-game-read` 只依赖 `fmlibre-core` 的公开类型和 `fmlibre-mem`，把上游私有的定向读取逻辑放在自己的代码里，指针列表则直接用 core 的 `PointerList`（见 [pointer-lists.md](pointer-lists.md)）：

| 文件 | 内容 |
| --- | --- |
| `player.rs` | `TeamPlayer` 与单球员读取；人员块偏移探测、姓名与位置解析也在这里 |
| `lib.rs` | `GameRead` trait 与 `Session` 实现：`club_at`、`human_clubs`、`team_objects_at`、`linked_team_addresses`、`team_players`、`agreed_moves` |

这些方法只做只读访问，并且只从游戏自身给出的指针开始（训练经理的经理列表、俱乐部球队列表、球队球员列表），不扫描 staff、俱乐部数组或全量球员数组。

### 已同意转会

`agreed_moves()` 读取转会经理的提议列表，取 state 19（已同意）且移动日期在游戏日期之后的转会/租借：

- 转会经理位置：先按已知构建的关系，取训练经理静态指针前 `0x9C8` 的位置，并用 `rtti::class_of` 校验类名；校验失败才用 `rtti::vtables` + `rtti::objects` 按类名查找；
- 找到的位置按插件基址、经理地址和 vtable 缓存在读取 crate 内，vtable 变化（读档后游戏重建经理）时自动重找；
- 只对 state 19 的少量提议用 `rtti::class_of` 校验类名，避免每次刷新都扫描整个插件；
- 按 person 指针反推球员对象，用与球队列表相同的 `player.rs` 读取，按 UID 去重并保留移动日期最晚的一条。

构建档案里没有新增 `transfer_manager` 字段，profile TOML 与上游保持一致。

## 增长窗口：`crates/fm27-growth-gui`

### `Cargo.toml`

```toml
eframe               窗口（glow 渲染，无 webview）
fmlibre-core         游戏连接、写入能力
fmlibre-mem          进程与指针类型
fm27-game-read       受控俱乐部、球队、球员读取
fm27-growth-model    共享规则
```

### `src/growth.rs`：计划与结算

规则本身来自 `fm27-growth-model`，这里只保留窗口侧需要读写的部分。

| 内容 | 说明 |
| --- | --- |
| `month_key` | 把 `FmDate` 转成 `年 × 12 + 月` |
| `plan_growth` | 用 `GameRead::human_clubs` 遍历俱乐部球队、关联球队（B 队），按 UID 去重，生成计划，只读 |
| `settle` | 按计划里的 `address`/`shift` 直接写 CA，并回读校验；玩家已移动或 CA 已变化则跳过 |
| `GrowthChange` | 计划中的一行，带写入所需的地址与人员块偏移 |

关键点：

- 球员只从受控俱乐部读取，不扫描 staff、俱乐部数组或全量球员数组；
- 年龄用十分位参与比较，所以 18.0 与 18.1、22.9 与 23.0 的边界是准确的；
- `address` 和 `shift` 只存在于 Rust 结构里，不参与序列化，GUI 关闭后也不会保存到设置文件。

### `src/main.rs`：窗口

| 内容 | 说明 |
| --- | --- |
| 设置 | 通过 model 的 `load_settings` / `update_settings` 读写 `%APPDATA%\fm27-growth\settings.json` |
| `install_fonts` | 依次尝试 `msyh.ttc`、`simhei.ttf`、`simsun.ttc`，解决中文方块 |
| `App` | 左侧设置与按钮，右侧状态、计划表格、日志 |
| 设置同步 | 数值变化时发送 `Command::Settings`，正在运行的 watcher 立即使用新规则 |
| 读档 | 只有游戏的读档计数变化才重置监听；日期倒退但未读档时什么都不写、直接忽略 |
| 退出 | `on_exit` 只保存增长窗口自己的字段，保留阵容窗口的 `formation` |

### `src/worker.rs`：后台线程

窗口线程不直接读内存，所有 `Process`/`Session` 操作都在这个线程里。

| 内容 | 说明 |
| --- | --- |
| `Command` | `Preview(GrowthSettings)`、`Settings(GrowthSettings)` |
| `Event` | `Log`、`Connected`、`Plan`、`Running` |
| `spawn` | 建立双向通道，启动名为 `fm27-growth` 的线程 |
| 自动连接 | 首次立即尝试，失败每 3 秒重试 |
| 首次预览 | 连接成功后自动预览一次，之后只由按钮触发 |
| 自动监听 | 能读到游戏日期即启动 watcher，否则每 2 秒重试 |
| `decide` | 计数变化 → 读档重置；月份前进 → 结算；月份相同或倒退 → 空闲 |
| 错误节流 | 相同错误只记录一次，成功后清空 |

## 阵容窗口：`crates/fm27-squad-gui`

```toml
chrono             本地时间，用于状态行的更新时间
eframe             窗口
fmlibre-core       游戏连接与球员摘要类型
fmlibre-mem        启动进程
fm27-game-read     受控俱乐部、球队、球员与已同意转会读取
fm27-growth-model  ACA/APA、阵型、缺口与出售规则
```

### `src/worker.rs`

| 内容 | 说明 |
| --- | --- |
| `Command` | `Refresh`、`Settings` |
| `Event` | `Status`、`Connected`、`Report` |
| `read_squad` | 读受控俱乐部、所属球队、关联 B 队，按 UID 去重；按 `TeamPlayer.team` 是否在本队集合判断租借在外；读 `GameRead::agreed_moves()`，`classify_moves` 把本队球员的转出排除、把转入加入，深度与出售共用这一份名单 |
| 自动刷新 | 连接后立即读一次，之后每 30 秒一次 |
| 编辑阵型 | `Command::Settings` 直接用上次读到的球员重新计算，不重新读内存 |
| 只读 | 不调用任何写入接口，包括只读的转会提议 |

### `src/main.rs`

| 内容 | 说明 |
| --- | --- |
| 顶部 | `Refresh`、`Rules`、状态/更新时间/日期，下面是 players / in squad / floor / loaned out / leaving / joining 指标条 |
| Positions | 位置、`Starters` 可编辑、Filled（已填/配额）、High（最高 APA）、Low（最低 APA）；底部汇总 `Needs depth` |
| 阵型编辑 | `Starters` 合计为 11 时立即应用；不为 11 时显示错误，保留上一次有效阵型 |
| Sell candidates | 右侧面板；姓名、年龄、CA、PA、ACA、APA；已挂牌球员不列出 |
| 阵型文件 | 启动时读 `formation.json`，`on_exit` 只保存最后一次有效阵型 |

## `fmlibre-core` 的引用方式

本仓库不包含 `fmlibre-core` 源码。`D:\My\git\FMLibreEditor` 的 `develop` 分支基于上游 revision `eb17f8f06007a570e550401358f6fa331bfb7610`，只多出一个提交：把 `transfer.rs` 的 `PointerList` 及其读取方法改为公开，让定向读取能遍历游戏的指针列表。根 `Cargo.toml` 引用这个分支：

```toml
fmlibre-core = { git = "file:///D:/My/git/FMLibreEditor", branch = "develop" }
fmlibre-mem = { git = "file:///D:/My/git/FMLibreEditor", branch = "develop" }
```

growth 需要的其余读取由 `fm27-game-read` 在公开 API 之上重新实现：

```rust
pub trait GameRead {
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String>;
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String>;
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String>;
}
```

`ClubIdentity`、`TeamPlayer`、`AgreedMove` 也都定义在 `fm27-game-read` 里，GUI 直接 `use fm27_game_read::*`。

## 其他文件

### 根 `Cargo.toml`

```toml
eframe = { version = "0.37", default-features = false, features = ["default_fonts", "glow"] }
```

统一依赖版本；同时新增：

```toml
[profile.dev]
debug = 0
incremental = true
```

本地编译不生成调试信息，`target` 更小，但仍然增量编译。

### `.github/workflows/`

只有 `growth-release.yml`。`growth-v*` 标签或手动运行时依次执行 `fmt`、`clippy`、`test`、release 构建；标签运行还会打包 zip、创建 draft Release，手动运行只上传 artifact。详见[构建与发布](build.md)。

### `README.md` 与 `docs/`

README 说明两个窗口、上游 git 依赖、启动与构建方式；规则、使用、构建发布、本文件放在 `docs/`。

## 没有改什么

- 没有复制或修改 `fmlibre-core`，只通过 Cargo git 依赖引用；
- 没有新增或修改 layout 偏移常量；
- 没有新增写内存的公开 API，`settle` 使用 core 已有的写入能力；
- 没有改动上游编辑器的 Tauri 界面；
- `fm27-game-read` 的读取全部只读。

## 升级上游时

先在 `D:\My\git\FMLibreEditor` 里同步上游，再把补丁 rebase 上去：

```powershell
git -C D:\My\git\FMLibreEditor fetch upstream
git -C D:\My\git\FMLibreEditor rebase upstream/main
```

然后让本仓库重新锁定：

```powershell
cargo update -p fmlibre-core -p fmlibre-mem
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

如果上游改了本仓库用到的公开 API，编译错误会落在 `fm27-game-read` 或 GUI 的读取代码里。补丁只改 `PointerList` 的可见性，rebase 冲突通常也只落在 `transfer.rs` 的这几行。
