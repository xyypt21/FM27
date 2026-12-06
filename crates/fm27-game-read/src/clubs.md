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
一定是俱乐部。调用方在拿它读取球队时，再用 `team_objects_at` 校验 UID 和球队反向
指针。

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
  → root + familiarity.managers 处的 begin 和 end
  → 要求 end - begin 正好是一个 keeper
  → keeper + familiarity.club 处的俱乐部地址
  → club_at()
  → 返回俱乐部；球队校验由调用方的 team_objects_at() 完成
```

### 为什么从训练经理开始

游戏把“人类经理”的记录挂在训练经理对象下。这个列表是游戏自己维护的入口，读它
比扫描整个职员表或俱乐部表更快，也不会把 AI 经理误认为人类经理。

上游负责找到训练经理的静态位置 `place.rva`；本文件只读取该位置上的指针，再按
layout 里的 `familiarity` 偏移取经理列表和俱乐部指针。

### 如何保证只有一个 keeper

列表头部有 `begin` 和 `end` 两个指针。这里要求列表正好包含一项：

```text
begin 和 end 都是 0          → 空列表，返回 None
begin 或 end 不是用户指针    → 错误
begin == end                 → 空列表，返回 None
end - begin 不等于 8         → 错误
[begin] 不是用户指针         → 错误
否则                        → 使用这个 keeper
```

这样既能正确处理空列表，也不会在有多个人类经理时静默只取第一个。当前工具面向
单人存档；如果发现超过一个 keeper，直接报错，而不是猜哪一个才是当前经理。

如果以后需要支持一个经理执教多个俱乐部，再把返回类型改回 `Vec`，并放宽这里的长度
检查。

### 职责边界

`human_club` 只回答“人类经理执教哪个俱乐部”，不读取球队。球队属于另一个问题：
调用方拿到俱乐部后调用 `team_objects_at`，由它检查 UID、球队列表和每支球队的反向
指针。这样球队列表只会读取一次，`clubs.rs` 也不需要依赖 `squad.rs`。

没有球队的俱乐部会让 `team_objects_at` 返回空列表；调用方仍然得到空阵容，但不会把
“俱乐部存在但没有球队”误报成 layout 错误。

### 什么时候返回错误

- layout 没有 `familiarity`：这个构建没有放训练经理，返回错误；
- 找不到训练经理：返回错误；
- 训练经理指针不是用户指针：返回错误；
- keeper 列表的 `begin` 或 `end` 不是用户指针：返回错误；
- 列表长度不是正好一个 keeper：返回错误；
- keeper 指针无效：返回错误；
- 读不出俱乐部 UID：返回错误。

这些错误是有意为之：如果结构明明存在，却读不出预期结果，通常说明 layout 与当前
游戏版本不匹配。返回 `None` 会让窗口安静地显示“没有俱乐部”，反而不容易发现问题。

只有训练经理列表为空时才返回 `None`，这是正常的“没有人类经理”状态。列表里有
keeper 但读不出时属于结构错误，不再当作空列表处理。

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
end              = 0x25333537488
list length      = 1 个 keeper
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

`clubs.rs` 只使用 `fmlibre-core` 和 `fmlibre-mem`，不依赖本 crate 的球队或球员读取：

```text
clubs.rs ──→ fmlibre-core / fmlibre-mem
```

球队校验在调用方完成，见 [squad.md](squad.md) 的 `team_objects_at`。

## 相关文件

- [lib.md](lib.md)：`GameRead::human_club`
- [squad.md](squad.md)：俱乐部球队和关联球队
- [pointer_list.md](pointer_list.md)：其他列表的读取方式
