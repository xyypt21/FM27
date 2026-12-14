# FM27

[![CI](https://github.com/xyypt21/FM27/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/xyypt21/FM27/actions/workflows/ci.yml)
[![Build](https://github.com/xyypt21/FM27/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/xyypt21/FM27/actions/workflows/build.yml)

Football Manager 27 的定向读取与修改工具。

```text
rust/
  Cargo.toml        workspace 清单
  Cargo.lock
  crates/
    fm27-app/       纯 Rust 进程：网页、HTTP 和监视
    fm27-bridge/    JSON 协议和单实例锁
    fm27-core/      配置、增长、阵容和月份规则
    fm27-game/      连接游戏、展开名单和写回 CA
python/             Python 命令行：增长规则、自动写入、月份监视
```

`rust-only` 分支正在把网页端搬到纯 Rust：`fm27-app` 已经能读游戏并渲染页面，M4 接上月份写入后就不再需要桥和 Python。`main` 仍使用 `fm27-bridge` + Python。

- Rust 的文件作用和依赖顺序见 `rust/README.md`；
- Rust 每个模块的详细说明在源码的 `//!` 和 `///` 注释里，用 `cargo doc --document-private-items --no-deps --open` 查看；
- Python 每个模块的说明在源码 docstring 里，用 `pdoc` 查看，方法见 `python/README.md`。

```powershell
cd rust
cargo build
cargo test

cd ..\python
python -m fm27
```

Python 命令行的说明见 `python/README.md`。

## 自动构建

`.github/workflows/build.yml` 在推送 `v*` 标签时，于 Windows 上构建单文件 `fm27.exe`，上传 `fm27-windows-x64` artifact，并创建附带该 exe 的 GitHub Release。例如：

```powershell
git tag v0.1.0
git push origin v0.1.0
```

本地构建仍然用 `python/build.ps1`。

## 许可证

本项目以 GPL-3.0-or-later 发布，全文见 [LICENSE](LICENSE)。
