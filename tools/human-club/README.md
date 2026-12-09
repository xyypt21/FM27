# fm27-human-club

读取 Football Manager 27 中人类经理（主控）控制的所有球队的 UID 和名字的小工具，包括第一队、青年队和二队。

在仓库根目录运行：

```text
cargo run -p fm27-human-club
```

输出制表符分隔的表格，第一行是表头：

```text
uid	name
899	纽伦堡第一足球俱乐部
2000069309	纽伦堡第一足球俱乐部19岁以下
876841	纽伦堡二队
```

每支球队一行。`uid` 是球队自己的 UID，当前 build 位于球队对象 `+0x0C`，不是俱乐部 UID：U19 有独立的 UID。`name` 对第一队用俱乐部全名，对其他球队优先读球队对象里的名称字符串。读不到时在 stderr 打出原因并返回非零退出码。

## 为什么这么读

工具不使用俱乐部总表，也不扫描插件内存。路径全部来自游戏自己的指针：

```text
上游 profile / layout
  → 训练经理（TRAINING_MANAGER）的静态位置
  → 训练经理 + familiarity.managers 处的 keeper 列表
  → keeper + familiarity.club 处的俱乐部对象
  → 俱乐部对象 + layout.club.uid 处的俱乐部 UID
  → 俱乐部对象 + layout.club.name 处的 FM string 指针，读出名字
  → 俱乐部 + layout.club.linked_teams 处的关联球队
  → 关联球队所属的俱乐部，再去重、继续展开
  → 每个俱乐部的全部球队
  → 球队对象 + 0x0C 处的球队 UID
  → 球队对象 + 0x18 处的 FM string 指针，读出青年队、二队的完整名称
```

训练经理的列表就是游戏为人类经理保存的那一份，因此不需要再判断哪家俱乐部“像”主控俱乐部。关联球队的校验和球队遍历共用 `linked_teams` 的规则：球队必须属于另一个俱乐部，并且出现在那个俱乐部自己的球队列表里。

## 依赖

```toml
fmlibre-core = { git = "https://github.com/tozmoz/FMLibreEditor.git", branch = "main" }
fmlibre-mem = { git = "https://github.com/tozmoz/FMLibreEditor.git", branch = "main" }
```

`fmlibre-core` 负责构建识别、layout、profile 和读取会话，`fmlibre-mem` 负责打开进程与读内存。本工具只补上“从训练经理走到俱乐部和球队，再读出球队 UID 与名字”这一段定向读取。

球队 UID 的 `+0x0C` 和名称的 `+0x18` 都不在上游 `TeamLayout` 里，是当前 build 实机确认的偏移；名称读不出时会回退到俱乐部简称加年龄档，不会因此失败。

## 限制

- 只在 Windows 上构建；游戏必须先加载存档。
- 读取的是游戏当前进程的内存，退出游戏或读档后需要重新运行。
- 以只读方式打开进程，不写入任何数据。
