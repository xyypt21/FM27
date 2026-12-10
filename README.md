# FM27

Football Manager 27 的定向读取与修改工具。

```text
src/              读取、写入与 JSON 桥实现
src/bin/          可执行入口：fm27-bridge
docs/             各源文件的说明
tools/
  human-club/     读取主控全部球队的 UID，包括青年队和二队
  team-players/   列出主控球队球员的名字、UID、年龄、CA、PA
python/           Python 界面：增长规则、CA 预览、确认写入、月份监视
```

读取与写入逻辑都在根 crate（`fm27-read`）的 `src/` 里；`tools/` 下每个工具只解析自己的输入并输出结果，不重复实现读取。桥也在同一个 crate 内，`src/bin/fm27-bridge.rs` 只调用库里的 `run_bridge`。增长规则、预览和月份监视在 `python/`。每个源文件的说明在 `docs/` 下：

```text
docs/lib.md
docs/bridge.md
docs/human.md
docs/players.md
docs/squad.md
docs/teams.md
docs/upstream.md
python/docs/boost.md
```

```powershell
cargo run -p fm27-human-club
cargo run -p fm27-team-players
cargo run --bin fm27-bridge
python python/fm27_preview.py
```

各工具和 Python 界面的说明见自己的 `README.md`。
