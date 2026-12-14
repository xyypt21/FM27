# FM27

[![CI](https://github.com/xyypt21/fm27-growth/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/xyypt21/fm27-growth/actions/workflows/ci.yml)
[![Release](https://github.com/xyypt21/fm27-growth/actions/workflows/release.yml/badge.svg?branch=main)](https://github.com/xyypt21/fm27-growth/actions/workflows/release.yml)

Football Manager 27 的定向读取与修改工具。单个 `fm27.exe` 同时提供本地网页和后台月份监视，不需要 Python，也不需要额外的桥进程。

## 使用

1. 启动 FM27 并读取存档；
2. 运行 `fm27.exe`，打开 <http://127.0.0.1:8765>；
3. 在页面里修改 `CA / month`、四个年龄和阵型，改动会自动保存到 exe 同目录的 `fm27.json`。

后台每 10 秒检查一次游戏日期：未读档时等待，换档时重置基线，月份前进时按当前参数写入 CA。页面显示状态、Buy、Sell、增长预览、阵容和最近日志。

同一时间只允许一个 `fm27` 进程。端口固定为 `127.0.0.1:8765`，不对外网开放。关闭控制台窗口或按 `Ctrl+C` 停止。

## 开发

需要 Rust 1.90 或更高版本：

```powershell
cargo build
cargo test
cargo clippy --workspace --all-targets -- -D warnings
```

debug 产物是 `target/debug/fm27.exe`。本地开发只构建 debug；release 只在发布时由 CI 构建。

## 文档

- [架构与模块](docs/architecture.md)
- [代码检查清单](docs/review.md)
- [发布流程](docs/release.md)

每个模块的详细说明在源码的 `//!` 和 `///` 注释里，可生成文档：

```text
cargo doc --document-private-items --no-deps --open
```

## 许可证

本项目以 GPL-3.0-or-later 发布，全文见 [LICENSE](LICENSE)。
