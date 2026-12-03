# 定向读取：已同意的转会

实现在 `fmlibre-core` 的 `growth` 模块（`growth::agreed_moves`）。

## 职责

读取游戏已同意、但还没到执行日期的转会和租借。

## 公开类型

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

`buyer_team` 是球员加入的球队，`seller_team` 是当前雇用他的球队（没有时为 0）。

## 读取流程

```text
layout.transfers
  → transfer_manager()
  → 报价列表（最多 200_000 条）
  → 只保留 state == 19 的报价
  → 检查 RTTI 类名是转会还是租借
  → 报价指向球员身份区块，减去 identity 偏移得到球员对象
  → 读取买方、卖方、转会日期
  → 只保留日期仍在未来的报价
  → 同一球员只保留日期最晚的一条
```

## 常量

| 常量 | 值 | 含义 |
| --- | --- | --- |
| `MOST_OFFERS` | `200_000` | 报价列表上限 |
| `TRAINING_TO_TRANSFER` | `0x9C8` | 转会经理静态指针相对训练经理的距离 |
| `AGREED` | `19` | 报价已同意、等待执行 |
| `LOAN` | `1` | 租借报价类型 |

## 转会经理缓存

查找类名很慢，因此缓存结果：

```rust
type KeptManager = Option<(u64, Option<(u64, u64)>)>;
static KEPT: Mutex<KeptManager> = Mutex::new(None);
```

- 按插件基址缓存；
- 每次用 vtable 判断经理是否还有效；
- 读档后 vtable 变化就重新查找；
- 找不到的基址也记住，避免反复搜索。

## 查找顺序

```text
profile.training_manager - 0x9C8
  → 校验 RTTI 类名
  → 失败则用 rtti::vtables + rtti::objects 找唯一对象
```

## 为什么只检查已同意的报价

报价列表里绝大多数还没同意。若对每条报价都做 RTTI 类名查找，整个插件要多花很多秒，所以先按状态过滤，再检查类名。

## 内存示例

转会经理与报价列表（地址为示例）：

```text
转会经理 0x0000_01F2_1A2B_8000
  +0x20  offers begin     0x0000_01F2_1A2C_0000   (报价指针数组)
  +0x28  offers end       0x0000_01F2_1A2C_1000
  +0x30  offers capacity  0x0000_01F2_1A2C_1000
```

数组里每个元素指向一条报价对象：

```text
[0x0000_01F2_1A2C_0000] → 报价 0x0000_01F2_1A2C_0800
```

一条已同意的报价：

```text
报价 0x0000_01F2_1A2C_0800
  +0x8D  u8   state       0x13                      (19, 已同意)
  +0x86  u8   kind        0x02                      (2 转会, 1 租借)
  +0x38  u64  person      0x0000_01F2_1A2C_1288     (球员身份区块)
  +0x40  u64  buyer       0x0000_01F2_1A2B_5000     (加入的球队)
  +0x50  u64  seller      0x0000_01F2_1A2C_3000     (雇用的球队)
  +0x7C  u32  move_day    0x07EB_00B6               (2027 年第 182 天)
```

`move_day` 的拆法：

```text
0x07EB_00B6
  & 0xFFFF  = 0x00B6 = 182   → 一年中的第几天
  >> 16     = 0x07EB = 2027  → 年份
```

球员对象不在报价里直接给出，而是身份区块：

```text
person            = 0x0000_01F2_1A2C_1288
identity 偏移     = 0x288
球员对象          = 0x0000_01F2_1A2C_1000
```

过滤规则在这个例子里表现为：

- `state != 0x13` → 跳过；
- `move_day <= 今天` → 跳过；
- 同一 UID 有多条报价 → 只留 `move_day` 最晚的。

## 租借

`kind == 0x01` 时标记为租借：

```text
  +0x86  u8   kind        0x01   → loan = true
```

## 相关文件

- `game-read-player.md`：`TeamPlayer` 的读取
- [pointer-lists.md](pointer-lists.md)：报价列表
- [lib.md](../crates/fm27-game-read/src/lib.md)：`GameRead::agreed_moves`
