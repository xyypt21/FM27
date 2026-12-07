# FM27

Football Manager 27 的定向读取工具。

```text
src/              读取实现：连接、人类俱乐部、球队名单、球员字段
tools/
  human-club/     读取主控俱乐部 UID
  team-players/   列出主控球队球员的名字、UID、年龄、CA、PA
```

读取逻辑都在根 crate（`fm27-read`）的 `src/` 里；`tools/` 下每个工具只解析自己的
输入并输出结果，不重复实现读取。每个源文件的说明见同目录下的 `.md`：

```text
src/lib.md
src/human.md
src/squad.md
src/upstream/mod.md
src/upstream/players.md
src/upstream/pointer_list.md
```

```powershell
cargo run -p fm27-human-club
cargo run -p fm27-team-players
```

各工具的说明见自己的 `README.md`。
