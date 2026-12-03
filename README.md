# FM27 Growth Tools

两个独立的 Football Manager 27 工具窗口，共用一套增长与阵容规则：

- `fm27-growth-gui`：每月按规则写入球员 CA 增长；
- `fm27-squad-gui`：显示 ACA/APA、阵型深度、缺口和出售候选。

它们不使用 Tauri 或 React，只依赖编辑器上游的 `fmlibre-core` 读取游戏内存。

## 与上游的关系

`fmlibre-core` 与 `fmlibre-mem` 来自 `xyypt21/FMLibreEditor` 的 `develop` 分支（本地在 `D:\My\git\FMLibreEditor`）。该分支基于上游 revision `eb17f8f06007a570e550401358f6fa331bfb7610`，多出公开 `PointerList` 与新增 `growth` 模块两个提交，补丁不提交给上游：

```toml
fmlibre-core = { git = "https://github.com/xyypt21/FMLibreEditor.git", branch = "develop" }
fmlibre-mem = { git = "https://github.com/xyypt21/FMLibreEditor.git", branch = "develop" }
```

FM27 的定向读取在 `fmlibre-core` 的 `growth` 模块里；本仓库的 `fm27-game-read` 只保留 `GameRead` 包装。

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
crates/fm27-game-read/      窗口使用的读取接口（读取实现在 core）
crates/fm27-growth-gui/     增长窗口
crates/fm27-squad-gui/      阵容窗口
docs/                       规则、使用、构建与实现说明
.github/workflows/          growth-release.yml
```

## 文档

- [增长规则](docs/rules.md)
- [阵容规则](docs/squad.md)
- [使用说明](docs/usage.md)
- [构建与发布](docs/build.md)
- [实现说明](docs/implementation.md)

## 升级上游

先在本地上游分支里同步，再把补丁 rebase 上去：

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

如果上游改了本仓库用到的公开 API，编译错误会落在 `fm27-game-read` 或 GUI 的读取代码里。

## License

GPL-3.0-or-later，与上游 `FMLibreEditor` 一致。
