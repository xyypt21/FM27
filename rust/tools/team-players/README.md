# fm27-team-players

列出 Football Manager 27 中人类经理执教俱乐部的所有球队里的所有球员。

在 `rust/` 目录运行：

```text
cargo run -p fm27-team-players
```

输出制表符分隔的表格，第一行是表头：

```text
name	uid	age	ca	pa
```

- `name`：游戏里的名和姓；姓名读不出时整次读取报错。
- `age`：按出生日期和游戏日期算出的年龄，一位小数，例如 `23.4`。
- `ca`、`pa`：当前能力和潜力，读取时检查是否在 1 到 200 之间。

读不到时在 stderr 打出原因并返回非零退出码。

## 读取路径

工具不使用俱乐部总表或球员总表。路径全部来自游戏自己的指针：

```text
训练经理（TRAINING_MANAGER）
  → keeper 列表里的俱乐部
  → 俱乐部 + club.teams 的球队列表，加上 club.linked_teams 的关联球队
  → 每支球队
  → 球队 + team.players 的球员指针列表
  → 每个球员对象：UID、姓名片段、年龄、CA、PA
```

灰人（`db::VIRTUAL_PLAYER`）没有真实能力字段，读取时跳过。

同一名球员如果同时出现在多支球队的名单里，工具会报错并返回非零退出码，不会输出重复行。

球员对象先按 RTTI 类名确认类型，再选 layout 的人员区块偏移：`db::ACTUAL_PLAYER` 用 0，`db::ACTUAL_PLAYER_AND_NON_PLAYER` 用 `0xF8`。类名不对或任一字段读不出时报错并返回非零退出码。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 读取的是游戏当前进程的内存，退出游戏或读档后需要重新运行。
- 以只读方式打开进程，不写入任何数据。
