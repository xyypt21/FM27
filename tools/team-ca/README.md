# fm27-team-ca

按 UID 把 Football Manager 27 中人类球队的一名球员的 CA 加一，最多加到 PA。

在仓库根目录运行：

```text
cargo run -p fm27-team-ca -- <uid>
```

UID 可以从 `fm27-team-players` 的输出里拿到。例如：

```text
cargo run -p fm27-team-ca -- 8601160
```

运行后会修改这名球员，并把修改后的结果打印到 stdout：

```text
name	uid	born	ca	pa
Alex McCarthy	8601160	1989-12-03	119	140
```

如果 CA 已经等于 PA，不会再增加，也不会报错，输出里两个数值相同。

## 写入路径

工具不使用俱乐部总表或球员总表，路径和 `fm27-team-players` 相同：

```text
训练经理（TRAINING_MANAGER）
  → keeper 列表里的俱乐部
  → 俱乐部 + club.teams 的球队列表
  → 每支球队
  → 球队 + team.players 的球员指针列表
  → 按 UID 找到球员对象
  → 读 CA 和 PA，把 CA + 1 写回，最多写到 PA
```

- 只在人类经理执教的球队里找 UID，找不到时报错；
- 同一名球员出现在多支球队名单里时直接报错；
- 写入前会校验 RTTI 类名，只处理 `db::ACTUAL_PLAYER` 和 `db::ACTUAL_PLAYER_AND_NON_PLAYER`；
- 读取 CA 和 PA 时检查是否在 1 到 200 之间，超出时报错，不写内存；
- CA 不会超过 PA。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 需要写权限：工具用 `Process::open_read_write` 打开游戏进程，和只读工具不同。
- 只改游戏内存，不会碰存档文件。游戏重新读档、重算能力或在界面上保存时，改动可能被覆盖。
- 不改 PA。
