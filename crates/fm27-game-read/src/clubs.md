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
一定是俱乐部。真正的校验放在 `human_clubs`：它要求俱乐部能通过
`team_objects_at` 列出球队，而那条路径会校验 UID 和球队反向指针。

## `human_clubs`：人类经理执教的俱乐部

```rust
pub(crate) fn human_clubs(session: &Session) -> Result<Vec<ClubIdentity>, String>
```

流程：

```text
layout.familiarity
  → manager_place(Manager::Training)
  → plugin.base + place.rva 处的静态指针
  → 训练经理对象
  → root + familiarity.managers 处的 (begin, end)
  → 每个 keeper
  → keeper + familiarity.club 处的俱乐部地址
  → club_at()
  → 按 UID 去重
  → 只保留 team_objects_at() 非空的俱乐部
```

### 为什么从训练经理开始

游戏把“人类经理”的记录挂在训练经理对象下。这个列表是游戏自己维护的入口，读它
比扫描整个职员表或俱乐部表更快，也不会把 AI 经理误认为人类经理。

上游负责找到训练经理的静态位置 `place.rva`；本文件只读取该位置上的指针，再按
layout 里的 `familiarity` 偏移取经理列表和俱乐部指针。

### 经理列表为什么不用 `PointerList`

这里读取的是 `(begin, end)` 两个地址，而不是完整的 `(begin, end, capacity)` 头部。
因此直接读两个 `u64` 就够了，不再额外设置经理数量上限：列表范围由游戏自己给出，
代码只检查起点是用户指针、终点不早于起点。

### 为什么是一个经理、多个俱乐部

这个接口描述的是“人类经理执教的俱乐部”，不是“俱乐部数量”。一个人类经理可能同时
执教俱乐部和代表队，列表里就会出现多条记录。因此遍历整个列表并收集所有拥有球队的
俱乐部，而不是只取第一条。

### 为什么要去重

同一个俱乐部可能被多条经理记录指向，例如主教练和职员记录同时存在，或者存档里
保留了旧记录。按 `uid` 去重可以避免窗口重复列出一家俱乐部。

### 为什么要求俱乐部有球队

调用方拿到俱乐部后要遍历球队和名单。一个没有球队的俱乐部对成长工具没有意义。
`team_objects_at` 还会验证俱乐部 UID 和每支球队是否指回该俱乐部，所以这里顺便
把“看起来像俱乐部但读不出球队”的对象过滤掉。

### 什么时候返回错误

- layout 没有 `familiarity`：这个构建没有放训练经理，返回错误；
- 找不到训练经理：返回错误；
- 训练经理指针不是用户指针：返回错误；
- 经理列表头不合法：返回错误；
- 列表非空，但没有任何一个条目能读出有效俱乐部：返回错误。

最后一条是有意为之：如果列表里明明有记录，却一个都读不出来，通常说明 layout 与
当前游戏版本不匹配。返回空列表会让窗口安静地显示“没有俱乐部”，反而不容易发现
问题。

如果列表本身就是空的（`begin == end`），则返回空 `Vec`，这是正常的“没有人类经理”
状态。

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
