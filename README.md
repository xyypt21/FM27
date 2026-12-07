# FM27

Football Manager 27 的定向读取工具。

```text
tools/
  human-club/   读取主控俱乐部 UID
```

每个工具都是一个独立的 crate，共享根 `Cargo.toml` 里的上游依赖。运行：

```powershell
cargo run -p fm27-human-club
```

各工具的说明见自己的 `README.md`。
