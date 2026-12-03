# 定向读取：单个球员

实现在 `fmlibre-core` 的 `growth` 模块（`growth::read_player`、`growth::team_players`）。

## 职责

从一个球员对象直接读取成长工具需要的字段，不依赖游戏的球员总表。

## 公开类型

```rust
pub struct TeamPlayer {
    pub uid: u32,
    pub name: String,
    pub date_of_birth: Option<FmDate>,
    pub current_ability: u16,
    pub potential_ability: i16,
    pub transfer_listed: bool,
    pub loan_listed: bool,
    pub positions: Vec<&'static str>,
    pub team: Option<u64>,
    pub employer_team: Option<u64>,
    pub address: u64,
    pub shift: u64,
}
```

- `positions`：评分至少为 `PLAYABLE_RATING` 的位置，按能力从高到低，使用 `POSITIONS` 的键。
- `team`：目前效力的球队。
- `employer_team`：合同所属球队，用于识别租借在外的球员。
- `address` / `shift`：对象地址和人员区块偏移，后续写入时无需重新定位。

## 读取步骤

```text
object
  → 读取对象类名
  → 按类名取人员区块偏移 shift（首次探测）
  → uid / 姓名 / 生日 / CA / PA
  → 位置评分
  → 合同：雇主球队、挂牌位
```

## 人员区块偏移

不同对象版本的字段位置不同。`person_shift` 会遍历 `p.person_block_shifts`，对每个候选打分，取得分最高的一个。

只有**随人员区块移动**的字段参与判断，因此不同候选会得到不同结果：

| 判据 | 权重 | 说明 |
| --- | --- | --- |
| UID 非零 | 1 | 先排除读不出 UID 的候选 |
| 合同指回身份区块 | 8 | 最强判据，两个独立字段必须吻合 |
| 生日是真实日期 | 4 | `FmDate::from_raw` 能解析，年份不晚于 2100 |
| 姓名片段 | 每个 1 | 只作辅助 |

分数相同时保留较小的偏移，也就是普通球员的 `0x0`。

合同检查是：

```text
contract = [object + contract偏移 + shift]
contract + 0x08 (owner) == object + identity偏移 + shift
```

`identity偏移` 默认就是 `person_block = 0x288`；读对偏移时这个等式成立，读错时几乎不可能。

## 姓名

优先顺序：

```text
常用名 → 名 + 姓 → 完整姓名 → UID xxxx
```

## 挂牌位

合同的 `listing` 字节：

```rust
transfer_listed = listing & 1 != 0;
loan_listed     = listing & 2 != 0;
```

## 位置

`natural_positions` 只保留评分不低于 `PLAYABLE_RATING` 的位置，按评分降序；同分时保持 `POSITIONS` 中的顺序。

## 内存示例

一个球员对象（地址和值都是示例）：

```text
球员 0x0000_01F2_1A2B_7000
  +0x294  u32  uid                0x03A3_0B96
  +0x264  u16  current_ability    0x00B4                (180)
  +0x266  i16  potential_ability  0x00B4                (180)
  +0x310  u16  day_of_year        0x00B6                (182)
  +0x312  u16  year               0x07EB                (2027)
  +0x2C8  u64  full_name          0x0000_01F2_1A2B_7100 → "Harry Kane"
  +0x2D8  u64  first_name         0x0000_01F2_1A2B_7120
  +0x2E0  u64  last_name          0x0000_01F2_1A2B_7140
  +0x2E8  u64  common_name        0x0000_0000_0000_0000  (无常用名)
  +0x150  u8×15 positions         [1, 1, 1, 16, 1, 2, 1, 17, 1, 2, 20, 2, 20, 1, 1]
  +0x330  u64  contract           0x0000_01F2_1A2B_7280
  +0x130  u64  team               0x0000_01F2_1A2B_5000
```

`positions` 的 15 个字节依次对应：

```text
GK SW DL DC DR DM ML MC MR AML AMC AMR ST WBL WBR
 1  1  1  16 1  2  1  17 1  2   20  2   20 1   1
```

`PLAYABLE_RATING = 15`，所以只保留评分不低于 15 的位置，按评分从高到低：
`AMC`、`ST`（同为 20，按 `POSITIONS` 顺序）、`MC`、`DC`。

### 偏移在内存里怎么用

普通球员的字段从 `person_block = 0x288` 起按原偏移读取：

```text
uid 在 +0x294
```

球员兼教练的对象前面多一个 0xF8 的区块，所有人员区块字段整体后移：

```text
uid 在 0x294 + 0xF8 = +0x38C
```

例如普通球员的合同检查：

```text
object              = 0x0000_01F2_1A2B_7000
shift               = 0x0
contract            = 0x0000_01F2_1A2B_7280
contract + 0x08     = 0x0000_01F2_1A2B_7288
object + 0x288 + 0  = 0x0000_01F2_1A2B_7288   ✓
```

若按 `shift = 0xF8` 读取：

```text
object + 0x288 + 0xF8 = 0x0000_01F2_1A2B_7380
contract + 0x08       ≠ 0x0000_01F2_1A2B_7380   ✗
```

因此 `0x0` 得分最高，普通球员优先。

### 合同对象

```text
合同 0x0000_01F2_1A2B_7280
  +0x08  u64  owner     0x0000_01F2_1A2B_7288   (指回球员身份区块)
  +0x10  u64  team      0x0000_01F2_1A2B_5000   (雇主球队)
  +0x57  u8   listing   0x03
```

`listing` 的位：

```text
0x01 → transfer_listed = true
0x02 → loan_listed     = true
0x03 → 两者都是
```

判断租借在外：

```text
team          = 0x0000_01F2_1A2B_5000   (目前效力的球队)
employer_team = 0x0000_01F2_1A2C_3000   (合同所属球队)
team != employer_team → 租借在外
```

## 相关文件

- `game-read-squad.md`：球队名单一次读取多名球员
- [pointer-lists.md](pointer-lists.md)：列表读取
