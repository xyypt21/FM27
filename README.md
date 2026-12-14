# FM27

[![CI](https://github.com/xyypt21/FM27/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/xyypt21/FM27/actions/workflows/ci.yml)
[![Build](https://github.com/xyypt21/FM27/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/xyypt21/FM27/actions/workflows/build.yml)

Football Manager 27 的定向读取与修改工具。

```text
rust/
  Cargo.toml
  Cargo.lock
  src/              定向读取、CA 写入、JSON 桥和模块文档
python/             Python 命令行：增长规则、自动写入、月份监视
```

读取、写入和 JSON 协议都在 `rust/src/` 里。Python 只负责增长规则、月份监视和写入调度。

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

`.github/workflows/build.yml` 在 Windows 上构建单文件 `fm27.exe`：

- 推送到 `main`：构建并上传 `fm27-windows-x64` artifact，保留 14 天；
- 推送 `v*` 标签：另外创建 GitHub Release，并附上 `fm27.exe`；
- 也可以在 Actions 页面手动运行 `Build`。

本地构建仍然用 `python/build.ps1`。

## 许可证

本项目以 GPL-3.0-or-later 发布，全文见 [LICENSE](LICENSE)。
