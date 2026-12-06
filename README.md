# FM27 Growth Tools

两个独立的 Football Manager 27 工具窗口，共用一套增长与阵容规则：

- `fm27-growth-gui`：每月按规则写入球员 CA 增长；
- `fm27-squad-gui`：显示 ACA/APA、阵型深度、缺口和出售候选。

它们不使用 Tauri 或 React，只依赖编辑器上游的 `fmlibre-core` 读取游戏内存。

## 与上游的关系

`fmlibre-core` 与 `fmlibre-mem` 直接来自上游 `tozmoz/FMLibreEditor` 的 `main` 分支：

```toml
fmlibre-core = { git = "https://github.com/tozmoz/FMLibreEditor.git", branch = "main" }
fmlibre-mem = { git = "https://github.com/tozmoz/FMLibreEditor.git", branch = "main" }
```

本仓库不再维护 FMLibreEditor fork。FM27 的定向读取在
`crates/fm27-game-read/src` 里，只使用上游的公开 API；偏移和 layout 由上游维护。

## 快速开始

```powershell
cargo run -p fm27-growth-gui
cargo run -p fm27-squad-gui
```

需要先启动 FM27 并读入一个存档。

## Release 构建

```powershell
cargo build -p fm27-growth-gui -p fm27-squad-gui --release
```

生成：

```text
target\release\fm27-growth-gui.exe
target\release\fm27-squad-gui.exe
```

## 目录

```text
Cargo.toml                  workspace 与上游 git 依赖
crates/fm27-growth-model/   纯规则：增长、年龄、ACA/APA、阵型、出售
crates/fm27-game-read/      窗口使用的定向读取接口与实现
crates/fm27-growth-gui/     增长窗口
crates/fm27-squad-gui/      阵容窗口
.github/workflows/          growth-release.yml
```

## 文档

读取层的每个源文件都在同目录有一份同名说明：

- [lib.md](crates/fm27-game-read/src/lib.md)：入口与接口
- [clubs.md](crates/fm27-game-read/src/clubs.md)：俱乐部身份与人类经理的俱乐部
- [players.md](crates/fm27-game-read/src/players.md)：单个球员
- [names.md](crates/fm27-game-read/src/names.md)：从游戏语言库查球员中文名
- [squad.md](crates/fm27-game-read/src/squad.md)：球队、名单与关联球队
- [transfer.md](crates/fm27-game-read/src/transfer.md)：已同意的转会
- [pointer_list.md](crates/fm27-game-read/src/pointer_list.md)：指针列表

## 升级上游

`Cargo.lock` 固定的是上游 `main` 的提交。需要更新时直接重新锁定：

```powershell
cargo update -p fmlibre-core -p fmlibre-mem
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

如果上游改了本仓库用到的公开 API，编译错误会落在 `fm27-game-read` 或 GUI 的读取代码里。

## License

GPL-3.0-or-later，与上游 `FMLibreEditor` 一致。
