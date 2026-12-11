# FM27

Football Manager 27 的定向读取与修改工具。

```text
rust/
  Cargo.toml
  Cargo.lock
  src/              定向读取、CA 写入和 JSON 桥
  docs/             各 Rust 源文件的说明
python/             Python 命令行：增长规则、CA 预览、月份监视
```

读取、写入和 JSON 协议都在 `rust/src/` 里。Python 只负责增长规则、月份监视和写入调度。

- Rust 的文件作用和依赖顺序见 `rust/README.md`；
- Rust 每个源文件的详细说明见 `rust/docs/README.md`；
- Python 每个模块的说明见 `python/docs/README.md`。

```powershell
cd rust
cargo build
cargo test

cd ..\python
python -m fm27 preview
python -m fm27 watch
```

Python 命令行的说明见 `python/README.md`。
