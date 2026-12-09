# fm27-human-club

读取 Football Manager 27 中人类经理（主控）控制的所有球队 UID 的小工具，包括第一队、青年队和二队。

在仓库根目录运行：

```text
cargo run -p fm27-human-club
```

每支球队输出一行 UID：

```text
899
2000069309
876841
```

`uid` 是球队自己的 UID，当前 build 位于球队对象 `+0x0C`。它和俱乐部 UID 是两个独立的标识，不保证相同：同一个俱乐部的第一队和 U19 也会有不同的 UID。读不到时在 stderr 打出原因并返回非零退出码。

## 为什么这么读

工具不使用俱乐部总表，也不扫描插件内存。路径全部来自游戏自己的指针：

```text
上游 profile / layout
  → 训练经理（TRAINING_MANAGER）的静态位置
  → 训练经理 + familiarity.managers 处的 keeper 列表
  → keeper + familiarity.club 处的俱乐部对象
  → 俱乐部对象 + layout.club.uid 处的俱乐部 UID
  → 俱乐部 + layout.club.linked_teams 处的关联球队
  → 关联球队所属的俱乐部，再去重、继续展开
  → 每个俱乐部的全部球队
  → 球队对象 + 0x0C 处的球队 UID
```

训练经理的列表就是游戏为人类经理保存的那一份，因此不需要再判断哪家俱乐部“像”主控俱乐部。关联球队的校验和球队遍历共用 `linked_teams` 的规则：球队必须属于另一个俱乐部，并且出现在那个俱乐部自己的球队列表里。

## 依赖

```toml
fmlibre-core = { git = "https://github.com/tozmoz/FMLibreEditor.git", branch = "main" }
fmlibre-mem = { git = "https://github.com/tozmoz/FMLibreEditor.git", branch = "main" }
```

`fmlibre-core` 负责构建识别、layout、profile 和读取会话，`fmlibre-mem` 负责打开进程与读内存。本工具只补上“从训练经理走到俱乐部和球队，再读出球队 UID”这一段定向读取。

球队 UID 的 `+0x0C` 不在上游 `TeamLayout` 里，是当前 build 实机确认的偏移。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 读取的是游戏当前进程的内存，退出游戏或读档后需要重新运行。
- 以只读方式打开进程，不写入任何数据。
