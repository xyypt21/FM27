# FM27

Football Manager 27 的定向读取与修改工具。

```text
rust/
  Cargo.toml
  Cargo.lock
  crates/
    fm27-bridge/    定向读取、CA 写入和 JSON 桥
  docs/             各 Rust 源文件的说明
python/             Python 命令行：增长规则、CA 预览、月份监视
```

读取、写入和 JSON 协议都在 `rust/crates/fm27-bridge/` 里。Python 只负责增长规则、月份监视和写入调度。每个源文件的说明在 `rust/docs/` 和 `python/docs/` 下：

```text
rust/docs/core.md
rust/docs/bridge.md
rust/docs/club.md
rust/docs/human.md
rust/docs/players.md
rust/docs/teams.md
rust/docs/upstream.md
python/docs/boost.md
python/docs/cli.md
```

```powershell
cd rust
cargo build -p fm27-bridge
cargo test --workspace

cd ..\python
python -m fm27 preview
python -m fm27 watch
```

Python 命令行的说明见 `python/README.md`。
