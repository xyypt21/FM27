# FM27

Football Manager 27 的定向读取与修改工具。

```text
src/              读取与写入实现：连接、人类俱乐部、球队名单、球员字段
docs/             各源文件的说明
tools/
  human-club/     读取主控全部球队的 UID，包括青年队和二队
  team-players/   列出主控球队球员的名字、UID、年龄、CA、PA
  team-ca/        给 23 岁及以下球员的 CA 加一，按年龄限制 PA 比例
  month-ca/       监视游戏月份，每月给年轻球员增加 CA，检测读档
```

读取与写入逻辑都在根 crate（`fm27-read`）的 `src/` 里；`tools/` 下每个工具只解析自己的输入并输出结果，不重复实现读取。每个源文件的说明在 `docs/` 下：

```text
docs/lib.md
docs/boost.md
docs/clubs.md
docs/human.md
docs/players.md
docs/squad.md
docs/teams.md
docs/upstream.md
```

```powershell
cargo run -p fm27-human-club
cargo run -p fm27-team-players
cargo run -p fm27-team-ca
cargo run -p fm27-month-ca
```

各工具的说明见自己的 `README.md`。
