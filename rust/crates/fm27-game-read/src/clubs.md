# 人类经理的俱乐部（`clubs.rs`）

文件：`rust/crates/fm27-game-read/src/clubs.rs`

## 为什么需要这个文件

两个窗口的第一件事都是“找到玩家的俱乐部”：增长窗口要列出本队球员，阵容窗口要按
本队阵型判断深度。游戏里没有“当前玩家俱乐部”这种直接字段，能用的入口有好几个，
但都不是零成本：

- **扫描俱乐部总表**：慢，而且会碰到未加载或已删除的对象；
- **扫描职员数组**：同样慢，还要从经理反查到俱乐部；
- **从训练经理列表读**：游戏自己维护、只含人类经理，一次指针追随就能到达。

这里选择第三条。它只读取内存，不扫描总表，也不经过俱乐部列表。返回的
`ClubIdentity` 只有 UID 和对象地址：

```rust
pub struct ClubIdentity {
    pub uid: u32,
    pub address: u64,
}
```

调用方不需要俱乐部名称，只需要这两项去读球队。

## 读取路径

```text
layout.familiarity
  → manager_place(Manager::Training)          上游给出的训练经理静态位置
  → plugin.base + place.rva 处的指针
  → 训练经理对象
  → root + familiarity.managers 处的 begin/end
  → 要求列表正好一项（keeper）
  → keeper + familiarity.club 处的俱乐部指针
  → 读 layout.club.uid，必须非 0
  → 返回 ClubIdentity
```

上游负责“训练经理放在插件哪个位置”以及 `familiarity` 的布局；本文件只做指针追随。
这是整个 crate 的分工原则：偏移来自上游，读取顺序由这里决定。

## 为什么要求“正好一个 keeper”

`end - begin` 必须等于 8：

```rust
if end.checked_sub(begin) != Some(8) {
    return Err("the training manager's keeper list does not hold exactly one club".to_owned());
}
```

当前工具只面向“一个人类经理、一个俱乐部”的存档。空列表、两个以上 keeper 都说明
结构不是预期形状，继续猜一个对象只会把错误推迟到更远的地方。用 `checked_sub` 是
为了防止 `end < begin` 时下溢。

如果以后要支持一个经理执教多家俱乐部，再把返回类型改成 `Vec` 并放宽这里即可。
现在不做，是因为没有需求，多一种状态只会让调用方多一个分支。

## 为什么只校验俱乐部 UID

```rust
let uid = process.read_u32(address + layout.club.uid)?;
if uid == 0 {
    return Err("the training manager's club is not one the editor understands".to_owned());
}
```

`keeper + familiarity.club` 可能读到空值、失效对象或根本不是俱乐部的地址。UID 为 0
在正常俱乐部里不会出现，读到 0 基本可以断定偏移或对象不对。

这里不读名称，也不读球队列表。对象是否真的是俱乐部、球队是否指回它，由调用方用
`team_objects_at` 再验证。这样 `clubs.rs` 不依赖 `squad.rs`，球队列表也只读一次。

## 为什么不逐个检查用户指针

`root`、`begin`、`keeper`、`address` 都会立刻被 `read_u64` / `read_u32` 解引用。地址
无效时读取直接失败，错误信息里带具体地址，比在每层前置一个格式判断更容易定位。
只有 `end - begin` 这种数值关系需要显式检查，因为它不会触发内存读取错误。

## 什么时候返回错误

- 当前构建没有 `familiarity`：说明这个版本不按预期放置训练经理；
- 找不到训练经理；
- keeper 列表不是正好一项；
- 任一指针读取失败；
- 俱乐部 UID 为 0。

这些都是“结构存在但对不上”的情况。这里不返回 `None`，是为了避免窗口安静地显示
“没有俱乐部”，把 layout 不匹配伪装成正常的空状态。

## 与存档加载的关系

连接会话时上游要求能找到游戏自己的球员列表，未加载存档会在 `connect()` 阶段就
失败。因此主菜单阶段一般不会走到这里。keeper 列表异常只会出现在“存档已加载、但
layout 与当前游戏版本不符”的情况下，这也正是应该显式报错的场景。

## 相关文件

- [lib.md](lib.md)：`GameRead::human_club`
- [squad.md](squad.md)：拿到俱乐部后读取球队
- [pointer_list.md](pointer_list.md)：其他列表的读取方式
