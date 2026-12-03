# 构建与发布

## 环境

- Rust 工具链（`rust-version = 1.90`）；
- Windows 构建需要 MSVC 工具链；
- FM27 对应版本的 layout/profile 已包含在上游 `fmlibre-core` 的 git 依赖中，无需额外准备。

## 开发运行

```powershell
cargo run -p fm27-growth-gui
cargo run -p fm27-squad-gui
```

## Release 构建

```powershell
cargo build -p fm27-growth-gui -p fm27-squad-gui --release
```

生成：

```text
target\release\fm27-growth-gui.exe
target\release\fm27-squad-gui.exe
```

体积相关配置：

- 根 `Cargo.toml` 的 `[profile.release]`：`lto = true`、`codegen-units = 1`、`strip = true`、`panic = "abort"`；
- `eframe` 关闭默认特性，只启用 `default_fonts` 和 `glow`，不使用 webview；
- 根 `Cargo.toml` 的 `[profile.dev]`：`debug = 0`，保留增量编译，本地 `target` 更小。

生成的 exe 是单文件，profile/layout 已编译进 `fmlibre-core`，不需要附带其他文件。

构建前请先关闭正在运行的程序，否则 Windows 会因覆盖 exe 报“拒绝访问”。

## 检查

```powershell
cargo fmt -p fm27-growth-model -p fm27-game-read -p fm27-growth-gui -p fm27-squad-gui
cargo test -p fm27-growth-model -p fm27-game-read -p fm27-growth-gui -p fm27-squad-gui
cargo clippy -p fm27-growth-model -p fm27-game-read -p fm27-growth-gui -p fm27-squad-gui --all-targets -- -D warnings
```

## 分支与上游

| 分支 | 用途 |
| --- | --- |
| `develop` | 日常开发 |
| `main` | 稳定分支；`growth-v*` 标签从这里打 |

上游不放进本仓库，也不做 merge。`Cargo.toml` 引用 `xyypt21/FMLibreEditor` 的 `develop` 分支：

```toml
fmlibre-core = { git = "https://github.com/xyypt21/FMLibreEditor.git", branch = "develop" }
fmlibre-mem = { git = "https://github.com/xyypt21/FMLibreEditor.git", branch = "develop" }
```

该分支基于上游 `eb17f8f06007a570e550401358f6fa331bfb7610`，多出公开 `PointerList` 和新增 `growth` 模块两个提交。

升级上游：

```powershell
git -C D:\My\git\FMLibreEditor fetch upstream
git -C D:\My\git\FMLibreEditor rebase upstream/main
cargo update -p fmlibre-core -p fmlibre-mem
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

`file://` 只在本机有效；发布工作流要能用，需要把 `develop` 推到远程，并把依赖换成仓库地址。

首次构建时 Cargo 会把上游仓库拉到自己的缓存里，之后使用缓存。

## 发布

本仓库只有一个工作流：

```text
.github/workflows/growth-release.yml
```

推送 `growth-v*` 标签即可检查、构建并创建草稿 Release：

```powershell
git tag growth-v0.1.0
git push origin growth-v0.1.0
```

工作流会依次：

1. `cargo fmt -p fm27-growth-model -p fm27-game-read -p fm27-growth-gui -p fm27-squad-gui -- --check`
2. `cargo clippy -p fm27-growth-model -p fm27-game-read -p fm27-growth-gui -p fm27-squad-gui --all-targets -- -D warnings`
3. `cargo test -p fm27-growth-model -p fm27-game-read -p fm27-growth-gui -p fm27-squad-gui`
4. `cargo build -p fm27-growth-gui -p fm27-squad-gui --release`
5. 把两个 exe 打包成 `FM27-Tools-<tag>.zip`；
6. 上传 artifact；
7. 创建 draft GitHub Release 并附加 zip。

在 Actions 页面手动运行该工作流时，同样会做检查和构建，但只保留 artifact，不会创建 Release。

如果创建 Release 时报权限错误，到 **Settings → Actions → General → Workflow permissions** 选择 **Read and write permissions**。

## 为什么不再同步分支

上游只作为 Cargo git 依赖，按 revision 读取。升级上游是改一个 `rev`，不是 merge，所以不会出现上游文件的冲突，也不会在本地留下上游源码副本。

