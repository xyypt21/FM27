# 定向读取：已同意的转会（`transfer.rs`）

文件：`crates/fm27-game-read/src/transfer.rs`

## 这个文件写什么

`transfer.rs` 读取游戏已经同意、但还没到执行日期的转会和租借。数据来源是转会
经理对象下的报价列表，不是扫描所有转会记录。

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

- `player`：从报价指向的球员对象读出的完整信息；
- `uid` / `name`：从 `player` 复制，方便列表排序和显示，沿用了既有调用方的接口；
- `buyer_team`：球员将加入的球队；
- `seller_team`：目前雇用他的球队，读不出时为 0；
- `move_day`：游戏执行转会的日期；
- `loan`：是否为租借。

## `agreed_moves`

```rust
pub(crate) fn agreed_moves(session: &Session) -> Result<Vec<AgreedMove>, MoveError>
```

流程：

```text
layout.transfers
  → find_transfer_manager()
  → 转会经理 + layout.transfers.offers 的报价列表
  → 遍历报价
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

### 为什么从报价列表读

游戏把所有转会谈判和已同意的报价都放在这个列表里。只读这一个入口，比扫描整个
存档里的转会记录更直接，也不会漏掉租借。

### 先按状态过滤

```rust
if state[0] != AGREED {
    continue;
}
```

列表里绝大多数报价还没有同意。先按状态过滤，可以避免对每一条报价都做后续的
指针读取和类名检查。真正需要处理的只是状态为 19 的报价。

### 类名检查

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
- `loan_class` 是 `layout.transfers.loan.offer_class` 的 mangled 名称（如果这个
  构建有租借 layout）。

只有能读出类名时才检查。某些平台或构建读不出 RTTI，此时 `class_of` 返回 `None`，
代码改为信任状态和后续字段。这样不会因为平台差异把整份列表清空。

### 从身份区块反推球员对象

报价里的 `person` 指向球员的身份区块，而不是对象起始地址：

```rust
let object = person.checked_sub(session.layout.player.identity())?;
```

`identity` 是身份区块相对球员对象起始处的偏移。减掉它，才能把对象交给
`read_player`。`checked_sub` 防止地址下溢。

### 日期检查

```rust
let word = process.read_u32(offer + t.offer_move_day).unwrap_or(0);
let move_day = FmDate::from_raw((word & 0xFFFF) as u16, (word >> 16) as u16);
```

低 16 位是一年中的第几天，高 16 位是年份。读不出时 `word` 为 0，`move_day` 为
`None`。

```rust
if let Some(today) = today
    && move_day.is_none_or(|day| day <= today)
{
    continue;
}
```

只有日期仍在未来时，报价才算“等待执行”。游戏会在当天执行转会并把状态推进到 20；
遗留的已同意旧记录不属于即将发生的转会。读不出今天时不做这个过滤，保留报价。

### 去重

同一名球员可能有多条已同意的报价。代码先按 `(uid, Reverse(move_day))` 排序，再按
UID 去重：

```rust
moves.sort_by_key(|moved| (moved.uid, std::cmp::Reverse(moved.move_day)));
moves.dedup_by_key(|moved| moved.uid);
```

这样同一球员只保留日期最晚的一条；没有日期的报价排在最后，只有在没有带日期报价
时才会留下。

## 查找转会经理

```rust
fn find_transfer_manager(session: &Session, class: &str) -> Option<u64>
```

```text
profile.training_manager
  → 减去 TRAINING_TO_TRANSFER (0x9C8)
  → plugin.base + rva 处的静态指针
  → 检查用户指针
  → 用 mangled class 校验对象类名
```

`layout.transfers.manager_class` 给出转会经理的 C++ 类名，`rtti::mangled` 把它变成
插件里的类名。只有类名匹配时才返回地址。

### 为什么用固定距离

目前上游的 profile 没有单独记录转会经理的静态位置。它位于训练经理静态指针之前
`0x9C8` 字节，这是当前已读取版本里的固定关系，不是 layout 字段。

```rust
const TRAINING_TO_TRANSFER: u64 = 0x9C8;
```

这是本 crate 里唯一带地址性质的本地常量。游戏大版本改变这个关系时，转会列表会
变成空，而不会崩溃。其余常量都是语义值或防御上限。

### 为什么校验失败就放弃

旧实现还会用 RTTI 扫描插件找唯一对象；现在的代码只做“固定位置 + 类名校验”：

```rust
rtti::class_of(process, plugin, manager).is_some_and(|name| name == expected)
```

扫描整个插件很慢，而且可能找到多个候选。固定位置读不到或类名不匹配时，返回
`None` 更安全：窗口显示没有已同意转会，而不是去猜一个可能错误的经理对象。

## 常量

| 常量 | 值 | 作用 |
| --- | --- | --- |
| `MOST_OFFERS` | `200_000` | 报价列表的防御上限 |
| `TRAINING_TO_TRANSFER` | `0x9C8` | 转会经理静态指针相对训练经理的距离 |
| `AGREED` | `19` | 报价已同意、等待执行的状态 |
| `LOAN` | `1` | 租借报价的类型值 |

`MOST_OFFERS` 不是游戏语义，只是防止错误头部导致一次读入巨量内存。正常存档的报价
数量远小于它。

## 返回值的边界

- `layout.transfers` 不存在：返回空 `Vec`，这个构建不提供转会布局；
- 找不到转会经理：返回空 `Vec`；
- 经理存在但报价列表头不合法：返回 `MoveError::NoTransfers`；
- 单条报价或单个球员读不出：跳过该条，继续处理其余报价。

这样窗口可以区分“没有已同意的转会”和“读到了转会经理但列表结构不对”。

## 相关文件

- [players.md](players.md)：`TeamPlayer` 和 `read_player`
- [pointer_list.md](pointer_list.md)：报价列表的读取
- [lib.md](lib.md)：`GameRead::agreed_moves`
