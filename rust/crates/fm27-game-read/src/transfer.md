# 已同意的转会（`transfer.rs`）

文件：`rust/crates/fm27-game-read/src/transfer.rs`

## 为什么需要这个文件

阵容窗口要区分“现有球员”和“即将离开 / 即将加入的球员”。这些信息来自游戏里已经
同意、但执行日期还没到的转会和租借。游戏把它们放在转会经理对象下的报价列表中，
而不是俱乐部对象里。

不读这个列表，窗口只能看到当前阵容，无法在出售/缺口计算里提前扣除将要离开的球员，
也无法把即将加盟的人算进来。扫描全存档的转会记录既慢又容易碰到旧记录，所以这里只
读一个入口：转会经理的报价列表。

```rust
pub struct AgreedMove {
    pub player: TeamPlayer,
    pub uid: u32,
    pub name: String,
    pub buyer_team: u64,
    pub seller_team: u64,
    pub move_day: Option<FmDate>,
    pub loan: bool,
}
```

## 为什么结果里带一份 `TeamPlayer`

`player` 是从报价指向的对象读出的完整球员，带 `address` 和 `shift`，后续如果要写
CA 可以直接使用。`uid` / `name` 是从 `player` 复制的展示字段，沿用既有调用方的
接口，避免每次显示都再取一次。

`buyer_team` 和 `seller_team` 是球队地址，不是 UID：上层本来就要用球队地址读名单，
这样不需要再反查。

## `agreed_moves` 流程

```text
layout.transfers
  → find_transfer_manager()
  → 转会经理 + layout.transfers.offers 的报价列表
  → 遍历报价：
       只保留 state == AGREED (19)
       能读出类名时，类名必须是转会或租借
       读 person、buyer
       person 是身份区块，减去 identity 得到球员对象
       读 seller、move_day
       只保留日期仍在未来的报价
       读球员
       读 kind，判断是否租借
  → 按球员 UID 去重，保留日期最晚的一条
```

## 为什么要先按状态过滤

```rust
if state[0] != AGREED {
    continue;
}
```

报价列表里绝大多数条目还没有同意。先按状态过滤，可以避免对每条报价都做后续的
指针读取和类名校验。只有状态 19 的报价才可能是“等待执行”的转会。

## 类名校验：为什么可以缺省

```rust
if let Some(name) = rtti::class_of(&session.process, &session.plugin, offer)
    && name != transfer_class
    && loan_class.as_ref() != Some(&name)
{
    continue;
}
```

类名来自上游的 RTTI 读取：

- `transfer_class` 是 `layout.transfers.offer_class` 的 mangled 名称；
- `loan_class` 是租借 layout 的类名（如果这个构建有）。

只有能读出类名时才检查。某些平台或构建读不出 RTTI，此时 `class_of` 返回 `None`，
代码改为信任状态和后续字段。这样不会因为平台差异把整份列表清空。能校验时仍要
校验，是为了排除列表里状态碰巧为 19 的其他对象。

## 从身份区块反推球员对象

```rust
let object = person.checked_sub(session.layout.player.identity())?;
```

报价里的 `person` 指向球员的身份区块，而不是对象起始地址。`identity` 是身份区块
相对对象起始处的偏移。减掉它才能把对象交给 `read_player`。`checked_sub` 防止地址
下溢；`is_user_pointer(person)` 在 `filter` 里进一步确认身份区块本身可读。

## 日期过滤：为什么要排除今天和过去

```rust
let word = process.read_u32(offer + t.offer_move_day).unwrap_or(0);
let move_day = FmDate::from_raw((word & 0xFFFF) as u16, (word >> 16) as u16);

if let Some(today) = today
    && move_day.is_none_or(|day| day <= today)
{
    continue;
}
```

低 16 位是一年中的第几天，高 16 位是年份。读不出时 `word` 为 0，`move_day` 为
`None`。

只有日期仍在未来时，报价才算“等待执行”。游戏会在当天执行转会并把状态推进到 20；
遗留的已同意旧记录不属于即将发生的转会。把今天及以前的都排除，可以避免把已经
发生过的操作重复算进阵容变化。读不出今天时不做这个过滤，保留报价，宁可多算也不
漏掉。

## 去重：为什么按 UID 保留最晚一条

```rust
moves.sort_by_key(|moved| (moved.uid, std::cmp::Reverse(moved.move_day)));
moves.dedup_by_key(|moved| moved.uid);
```

同一名球员可能有多条已同意报价（例如先租后买、改期）。窗口只需要知道“这名球员
最终会去哪、什么时候”。按 `(uid, 最晚日期)` 排序后去重，保留日期最晚的一条；没有
日期的报价排在最后，只有在没有带日期报价时才留下。

## 查找转会经理：为什么用固定距离

```rust
const TRAINING_TO_TRANSFER: u64 = 0x9C8;

profile.training_manager
  → 减去 TRAINING_TO_TRANSFER
  → plugin.base + rva 处的静态指针
  → 检查用户指针
  → 用 mangled class 校验对象类名
```

目前上游 profile 没有单独记录转会经理的静态位置。它位于训练经理静态指针之前
`0x9C8` 字节，这是当前已读取版本里的固定关系，不是 layout 字段。

这是本文件里唯一带地址性质的本地常量。游戏大版本改变这个关系时，转会列表会变成
空，而不会崩溃；这比扫描插件猜一个对象安全。

旧实现还会用 RTTI 扫描插件找唯一对象。扫描很慢，而且可能找到多个候选。现在只做
“固定位置 + 类名校验”：读不到或类名不匹配就返回 `None`，窗口显示没有已同意转会。

## 常量

| 常量 | 值 | 必要性 |
| --- | --- | --- |
| `MOST_OFFERS` | `200_000` | 防止错误头部一次读入巨量内存 |
| `TRAINING_TO_TRANSFER` | `0x9C8` | 转会经理静态指针相对训练经理的距离 |
| `AGREED` | `19` | 已同意、等待执行的状态 |
| `LOAN` | `1` | 租借报价的类型值 |

`MOST_OFFERS` 不是游戏语义，只是防御上限。正常存档的报价数量远小于它。

## 返回值的边界

- `layout.transfers` 不存在：返回空 `Vec`，这个构建不提供转会布局；
- 找不到转会经理：返回空 `Vec`；
- 经理存在但报价列表头不合法：返回 `MoveError::NoTransfers`；
- 单条报价或单个球员读不出：跳过该条，继续处理其余报价。

前两种是“没有数据”，第三种是“结构不对”。分开返回，窗口才能区分“没有已同意
转会”和“读到了经理但列表坏了”。

## 相关文件

- [players.md](players.md)：`TeamPlayer` 和 `read_player`
- [pointer_list.md](pointer_list.md)：报价列表的读取
- [lib.md](lib.md)：`GameRead::agreed_moves`
