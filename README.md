# FM27

Football Manager 27 的定向读取工具。

```text
tools/
  read/           共用读取层：连接、人类俱乐部、球队名单
  human-club/     读取主控俱乐部 UID
  team-players/   列出主控球队球员的名字、UID、年龄、CA、PA
```

每个工具都是一个独立的 crate，共用 `tools/read` 与根 `Cargo.toml` 里的上游依赖。

```powershell
cargo run -p fm27-human-club
cargo run -p fm27-team-players
```

各工具的说明见自己的 `README.md`。
