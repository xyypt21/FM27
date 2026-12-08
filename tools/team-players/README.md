# fm27-team-players

列出 Football Manager 27 中人类经理执教球队的所有球员。

在仓库根目录运行：

```text
cargo run -p fm27-team-players
```

输出制表符分隔的表格，第一行是表头：

```text
name	uid	age	ca	pa
```

- `name`：游戏里的名和姓；都没有时用 `UID <uid>`。
- `age`：按游戏当前日期算出的整岁年龄；生日缺失时留空。
- `ca`、`pa`：当前能力和潜力。`pa` 为负数时表示潜力是一个范围。

读不到时在 stderr 打出原因并返回非零退出码。

## 读取路径

工具不使用俱乐部总表或球员总表。路径全部来自游戏自己的指针：

```text
训练经理（TRAINING_MANAGER）
  → keeper 列表里的俱乐部
  → 俱乐部 + club.teams 的球队列表
  → 第一支球队（高级队）
  → 球队 + team.players 的球员指针列表
  → 每个球员对象：UID、姓名片段、生日、CA、PA
```

球员对象先按 RTTI 类名确认是 `db::ACTUAL_PLAYER`，再按 layout 的固定人员区块偏移读取（shift 为 0）。类名不符或字段读不出时跳过；球队名单里是普通球员，不使用球员兼教练的 `0xF8` 偏移。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 读取的是游戏当前进程的内存，退出游戏或读档后需要重新运行。
- 以只读方式打开进程，不写入任何数据。
