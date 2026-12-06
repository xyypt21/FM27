# 定向读取：俱乐部身份与人类经理的俱乐部（`clubs.rs`）

文件：`crates/fm27-game-read/src/clubs.rs`

## 这个文件写什么

`clubs.rs` 从俱乐部对象本身读取身份，并从训练经理的列表找出人类经理执教的俱乐部。
它不经过游戏的俱乐部总表，也不扫描职员数组。

公开类型只有一个：

```rust
pub struct ClubIdentity {
    pub uid: u32,
    pub address: u64,
}
```

`uid` 是俱乐部 UID，`address` 是俱乐部对象地址。调用方只需要 UID 和地址来读取
球队，不读取俱乐部名称。

## `club_at`：从一个地址读俱乐部

```rust
pub(crate) fn club_at(session: &Session, address: u64) -> Option<ClubIdentity>
```

读取顺序：

```text
address
  → 检查是不是用户指针
  → 读 layout.club.uid，要求非 0
  → 返回 ClubIdentity { uid, address }
```

UID 为 0 时直接拒绝。游戏不会给正常俱乐部分配 UID 0，读到 0 通常说明偏移不对，
或者这个对象根本不是俱乐部。

这里不再读取名称，因此 `club_at` 只保证“地址可读且带非零 UID”，不单独保证对象
一定是俱乐部。真正的校验放在 `human_club`：它要求俱乐部能通过
`team_objects_at` 列出球队，而那条路径会校验 UID 和球队反向指针。

## `human_club`：人类经理执教的俱乐部

```rust
pub(crate) fn human_club(session: &Session) -> Result<Option<ClubIdentity>, String>
```

流程：

```text
layout.familiarity
  → manager_place(Manager::Training)
  → plugin.base + place.rva 处的静态指针
  → 训练经理对象
  → root + familiarity.managers 处的 begin
  → 只读 begin 指向的第一个 keeper（多出的忽略）
  → keeper + familiarity.club 处的俱乐部地址
  → club_at()
  → 只保留 team_objects_at() 非空的俱乐部
```

### 为什么从训练经理开始

游戏把“人类经理”的记录挂在训练经理对象下。这个列表是游戏自己维护的入口，读它
比扫描整个职员表或俱乐部表更快，也不会把 AI 经理误认为人类经理。

上游负责找到训练经理的静态位置 `place.rva`；本文件只读取该位置上的指针，再按
layout 里的 `familiarity` 偏移取经理列表和俱乐部指针。

### 为什么不读 `end`

当前只需要第一个 keeper，因此不读列表头部的 `end`，只读 `begin`：

```text
begin 不是用户指针        → 当作空列表
[begin] 不是用户指针      → 当作空列表
否则                     → 使用这个 keeper
```

代价是：空列表如果仍保留一个合法的 `begin`，代码会去读那个未使用的槽位。实际上
槽位里的 keeper 通常为 0 或垃圾值，会被第二道指针检查挡住；这不是结构上的保证。
不过当前工具只有在存档加载后才能建立会话，主菜单阶段会在 `connect()` 就失败，
不会走到这里。

### 为什么只读一个 keeper

当前工具面向单人存档，实测的训练经理列表只有一个 keeper。因此不再遍历列表，而是：

- `begin` 不是用户指针：没有人类经理，返回 `None`；
- `begin` 处的 keeper 不是用户指针：同样返回 `None`；
- 否则使用第一个 keeper，返回 `Some(club)`，后面的条目直接忽略。

这样代码最短，但不会读取第二个及之后的 keeper。如果以后需要支持一个经理执教多个
俱乐部，再把返回类型改回 `Vec` 并遍历列表即可。

### 为什么要求俱乐部有球队

调用方拿到俱乐部后要遍历球队和名单。一个没有球队的俱乐部对成长工具没有意义。
`team_objects_at` 还会验证俱乐部 UID 和每支球队是否指回该俱乐部，所以这里顺便
把“看起来像俱乐部但读不出球队”的对象过滤掉。

### 什么时候返回错误

- layout 没有 `familiarity`：这个构建没有放训练经理，返回错误；
- 找不到训练经理：返回错误；
- 训练经理指针不是用户指针：返回错误；
- 读不出俱乐部 UID：返回错误；
- 俱乐部没有球队：返回错误。

这些错误是有意为之：如果结构明明存在，却读不出预期结果，通常说明 layout 与当前
游戏版本不匹配。返回 `None` 会让窗口安静地显示“没有俱乐部”，反而不容易发现问题。

如果训练经理列表为空，或者第一个 keeper 指针无效，则返回 `None`，这是正常的
“没有人类经理”状态。

### 存档加载前

当前工具不会在“没有存档”的状态下读取俱乐部。`connect()` 建立会话时需要找到
游戏自己的球员列表，未加载存档时会直接返回：

```text
could not find the player list; load a save (not just the main menu) and try again
```

因此主菜单阶段通常连 `human_club` 都不会调用。上面的 `None` 处理只用于
“存档已加载，但训练经理列表暂时为空”这种状态。

## 实机验证

在 FM27 Game Pass `0.9.2562.0`、游戏内日期 `2026-07-06` 的存档上读到：

```text
familiarity.managers offset = 0x40
familiarity.club     offset = 0x78

root             = 0x25282151120
root + 0x40      = 0x25282151160
begin            = 0x25333537480
[begin] keeper   = 0x253254f0640
keeper + 0x78    = 0x253254f06b8
club address     = 0x25308340fb0
club UID         = 899

team_objects_at  = 2 支球队（26 + 19 名球员）
human_club()     = Some(俱乐部)
```

地址每次启动都会变化，这里只用于说明各层指针的关系：

```text
训练经理对象
  +0x40  begin ──► [ keeper 指针 ] ──► keeper 对象
                                       +0x78 俱乐部指针
                                            │
                                            ▼
                                       俱乐部对象
                                         +uid = 899
```

## 依赖关系

`clubs.rs` 依赖 `squad::team_objects_at` 做最后一步校验：

```text
clubs.rs ──→ squad.rs ──→ players.rs
```

没有把球队校验再写一遍，是为了让“俱乐部必须有球队”和“球队必须指回俱乐部”只有
一份实现。

## 相关文件

- [lib.md](lib.md)：`GameRead::human_club`
- [squad.md](squad.md)：俱乐部球队和关联球队
- [pointer_list.md](pointer_list.md)：其他列表的读取方式
