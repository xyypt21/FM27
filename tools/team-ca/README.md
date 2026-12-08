# fm27-team-ca

把 Football Manager 27 中人类经理执教俱乐部的所有球队球员的 CA 加一。

在仓库根目录运行：

```text
cargo run -p fm27-team-ca
```

运行后会先修改，再把修改后的名单打印到 stdout：

```text
name	uid	ca	pa
Alex McCarthy	8601160	119	140
```

改动的球员数输出到 stderr：

```text
updated 76 players
```

## 写入路径

工具不使用俱乐部总表或球员总表，路径和 `fm27-team-players` 相同：

```text
训练经理（TRAINING_MANAGER）
  → keeper 列表里的俱乐部
  → 俱乐部 + club.teams 的球队列表
  → 每支球队
  → 球队 + team.players 的球员指针列表
  → 每个球员对象：先读 CA，再把 CA + 1 写回
```

- 同一名球员出现在多支球队名单里时直接报错，不会重复加；
- 写入前会校验 RTTI 类名，只处理 `db::ACTUAL_PLAYER` 和 `db::ACTUAL_PLAYER_AND_NON_PLAYER`；
- CA 是 `u16`，加一后超出范围时整次运行报错。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 需要写权限：工具用 `Process::open_read_write` 打开游戏进程，和只读工具不同。
- 只改游戏内存，不会碰存档文件。游戏重新读档、重算能力或在界面上保存时，改动可能被覆盖。
- 不检查 CA 是否超过 PA，也不改 PA。
