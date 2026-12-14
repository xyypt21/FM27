# FM27

[![CI](https://github.com/xyypt21/FM27/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/xyypt21/FM27/actions/workflows/ci.yml)
[![Build](https://github.com/xyypt21/FM27/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/xyypt21/FM27/actions/workflows/build.yml)

Football Manager 27 的定向读取与修改工具。单个 `fm27.exe` 同时提供本地网页和后台月份监视，不需要 Python，也不需要额外的桥进程。

## 使用

1. 启动 FM27 并读取存档；
2. 运行 `fm27.exe`，打开 <http://127.0.0.1:8765>；
3. 在页面里修改 `CA / month`、四个年龄和阵型，改动会自动保存到 exe 同目录的 `fm27.json`。

后台每 10 秒检查一次游戏日期：

- 未读档时等待；
- 换档时重置基线；
- 月份前进时按当前参数写入 CA；
- 页面显示状态、Buy、Sell、增长预览、阵容和最近日志。

同一时间只允许一个 `fm27` 进程。端口固定为 `127.0.0.1:8765`，不对外网开放。关闭控制台窗口或按 `Ctrl+C` 停止。

## 结构

```text
rust/
  Cargo.toml        workspace 清单
  Cargo.lock
  crates/
    fm27-app/       纯 Rust 入口：网页、HTTP、月份监视和写入
    fm27-core/      配置、增长、阵容和月份规则
    fm27-game/      连接游戏、展开名单和写回 CA
build.ps1           构建 dist/fm27.exe
```

Rust 的文件作用、依赖顺序和测试说明见 [rust/README.md](rust/README.md)。每个模块的详细说明在源码的 `//!` 和 `///` 注释里，可生成文档：

```text
cd rust
cargo doc --document-private-items --no-deps --open
```

## 开发

需要 Rust 1.90 或更高版本：

```powershell
cd rust
cargo build
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

debug 产物是 `rust/target/debug/fm27.exe`。本地开发只构建 debug；release 只在打包或发布时使用。

## 自动构建

`.github/workflows/build.yml` 在推送 `v*` 标签时，于 Windows 上运行 `build.ps1`，生成 `dist/fm27.exe`，上传 `fm27-windows-x64` artifact，并创建附带该 exe 的 GitHub Release。

构建脚本会检查产物体积不超过 2 MiB：

```powershell
powershell -ExecutionPolicy Bypass -File build.ps1
```

发布示例：

```powershell
git tag v0.2.0
git push origin v0.2.0
```

## 许可证

本项目以 GPL-3.0-or-later 发布，全文见 [LICENSE](LICENSE)。
