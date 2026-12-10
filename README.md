# FM27

Football Manager 27 的定向读取与修改工具。

```text
src/              读取与写入实现：连接、人类俱乐部、球队名单、球员字段
docs/             各源文件的说明
tools/
  human-club/     读取主控全部球队的 UID，包括青年队和二队
  team-players/   列出主控球队球员的名字、UID、年龄、CA、PA
  month-ca/       监视游戏月份，每月给年轻球员增加 CA，检测读档；带 --preview 只看不改
  bridge/         常驻 JSON 桥，供 Python 等外部程序连接、读取名单、预览和写回 CA
python/           Python 只读预览界面：连接、名单、下个月 CA 预览
```

读取与写入逻辑都在根 crate（`fm27-read`）的 `src/` 里；`tools/` 下每个工具只解析自己的输入并输出结果，不重复实现读取。每个源文件的说明在 `docs/` 下：

```text
docs/lib.md
docs/boost.md
docs/human.md
docs/players.md
docs/squad.md
docs/teams.md
docs/upstream.md
```

```powershell
cargo run -p fm27-human-club
cargo run -p fm27-team-players
cargo run -p fm27-month-ca
cargo run -p fm27-month-ca -- --preview
cargo run -p fm27-month-ca -- --delta=2 --growth-age=23 --ninety-age=21 --eighty-age=19 --seventy-age=17 --preview
cargo run -p fm27-bridge
python python/fm27_preview.py
```

各工具的说明见自己的 `README.md`。
