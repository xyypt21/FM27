# FM27

Football Manager 27 的定向读取与修改工具。

```text
crates/
  fm27-read/      读取、校验与 CA 写入库
  fm27-bridge/    JSON 桥与 fm27-bridge.exe 入口
docs/             各源文件的说明
tools/
  human-club/     读取主控全部球队的 UID，包括青年队和二队
  team-players/   列出主控球队球员的名字、UID、年龄、CA、PA
python/           Python 命令行与界面：增长规则、CA 预览、月份监视
```

读取与写入逻辑在 `crates/fm27-read/src/` 里；`tools/` 和 `crates/fm27-bridge/` 只解析自己的输入、调用库并输出结果，不重复实现读取。增长规则、预览和月份监视在 `python/`。每个源文件的说明在 `docs/` 下：

```text
docs/lib.md
docs/bridge.md
docs/club.md
docs/human.md
docs/players.md
docs/teams.md
docs/upstream.md
python/docs/boost.md
python/docs/cli.md
```

```powershell
cargo run -p fm27-human-club
cargo run -p fm27-team-players
cargo run -p fm27-bridge
cd python
python -m fm27 preview
python -m fm27 ui
```

各工具和 Python 命令行/界面的说明见自己的 `README.md`。
