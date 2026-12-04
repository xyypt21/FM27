# 定向读取：单个球员（`players.rs`）

文件：`crates/fm27-game-read/src/players.rs`

## 这个文件写什么

`players.rs` 把一个球员对象直接解析成 `TeamPlayer`，不经过游戏的球员总表。它同时
负责判断对象的人员区块偏移 `shift`，因为不同类别的球员对象（普通球员、球员兼教练）
字段位置不同。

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

字段的用途：

| 字段 | 用途 |
| --- | --- |
| `uid` | 球员身份，用于去重和后续写入 |
| `name` | 窗口显示 |
| `date_of_birth` | 计算年龄和增长目标 |
| `current_ability` / `potential_ability` | 增长规则 |
| `transfer_listed` / `loan_listed` | 转会与租借状态 |
| `positions` | 阵容深度与位置判断 |
| `team` | 当前效力的球队 |
| `employer_team` | 合同所属球队，用于识别租借在外 |
| `address` | 球员对象地址，后续写入直接使用 |
| `shift` | 该对象的人员区块偏移，后续写入继续使用 |

`address` 和 `shift` 不是展示字段，而是“读出后还能写回去”的定位信息。增长窗口在
预览后要修改 CA，如果重新从名单里找对象、重新判断偏移，就会多一次读取，也可能
在两次读取之间遇到存档变化。把定位信息一起返回，写入时可以直接定位到同一块内存。

## `read_player`

```rust
pub(crate) fn read_player(
    process: &Process,
    p: &PlayerLayout,
    c: &ContractLayout,
    object: u64,
    shifts: &mut HashMap<u64, u64>,
) -> Option<TeamPlayer>
```

读取步骤：

```text
object
  → 检查用户指针
  → 读对象类名（vtable 指针）
  → 按类名取 shift；第一次遇到该类名时探测
  → UID 必须非 0
  → 生日、CA、PA（读不出任何一个就放弃）
  → 姓名、位置、当前球队
  → 合同：雇主球队、挂牌字节
  → 组装 TeamPlayer
```

### 为什么用类名缓存 `shift`

同一个类的对象，人员区块偏移相同；地址不同不影响 layout。`shifts` 以对象类名
（对象起始处的 vtable 指针）为键，缓存已经探测出的 `shift`：

```rust
let class = process.read_u64(object).ok()?;
let shift = *shifts.entry(class).or_insert_with(|| person_shift(process, p, c, object));
```

一支球队里可能有二十多个球员，同一类名只探测一次，比每个球员都重新打分便宜。
`team_players` 和 `agreed_moves` 都会传入自己的 `HashMap`，所以缓存范围由调用方决定。

### 为什么不能固定 `shift`

`PlayerLayout` 里有一组候选偏移 `person_block_shifts`。普通球员通常从 `0` 开始，
球员兼教练的对象前面可能多出一块，字段整体后移。代码统一用：

```rust
object + p.at(offset, shift)
```

读取字段。`shift` 选错时，UID、生日、合同等字段会互相矛盾。

### `person_shift`：给候选偏移打分

```rust
fn person_shift(process, p, c, object) -> u64
```

遍历 `p.person_block_shifts`，对每个候选调用 `shift_score`，取得分最高的一个。
分数相同则保留先出现的候选；候选列表通常按普通球员优先排列，因此普通球员会赢。

`shift_score` 的判据：

| 判据 | 加分 | 原因 |
| --- | --- | --- |
| UID 非 0 | 1（基础） | 读不出 UID 的候选直接排除 |
| 合同指回身份区块 | 8 | 最强判据，两个独立字段必须吻合 |
| 生日是真实日期 | 4 | 读错偏移通常得到 0、越界日期或荒唐年份 |
| 全名可读 | 1 | 辅助 |
| 名可读 | 1 | 辅助 |
| 姓可读 | 1 | 辅助 |

合同检查的等式是：

```text
contract + c.owner == object + p.identity() + shift
```

`contract` 从 `object + p.contract + shift` 读出。合同里的 `owner` 指回球员身份区块，
而身份区块位于对象起始处偏移 `p.identity()`、再随人员区块移动 `shift`。偏移读对时
这个等式自然成立；读错时几乎不可能碰巧成立。

生日检查使用 `FmDate::from_raw`，并要求年份不晚于：

```rust
const LATEST_BIRTH_YEAR: u16 = 2100;
```

这个上限与校准逻辑一致，只用于排除明显错误的候选，不参与业务计算。

### 为什么姓名只做辅助

姓名指针读不出，可能是对象还没有名字、字符串布局不同，或者只是一个空字段。把姓名
作为唯一判据会误伤这些情况。因此姓名每个片段只加 1 分，真正决定结果的是合同和
生日。

## 字段读取细节

### UID

```rust
let uid = process.read_u32(at(p.uid)).ok().filter(|&uid| uid != 0)?;
```

UID 是对象身份的核心。读不出或为 0 时整个球员放弃，调用方会跳过这个对象。

### 生日、CA、PA

```rust
date_of_birth: FmDate::from_raw(u16_at(p.date_of_birth)?, u16_at(p.date_of_birth + 2)?),
current_ability: u16_at(p.current_ability)?,
potential_ability: u16_at(p.potential_ability)? as i16,
```

这三项是增长规则必需的。任何一个读不出，`read_player` 返回 `None`，而不是返回一个
字段缺失的球员让上层猜测。

### 姓名

```text
常用名 → 名 + 姓 → 全名 → UID xxxx
```

`display_name` 按这个顺序取第一个可用的组合。全名和名、姓分别来自不同的 FM 字符串
指针。名称读取失败不会导致球员被丢弃，只影响显示。

### 位置

```rust
let positions = process.read_bytes(at(p.positions), POSITIONS.len()).ok()
    .map(natural_positions)
    .unwrap_or_default();
```

`natural_positions` 只保留评分不低于 `PLAYABLE_RATING` 的位置，按评分从高到低；
同分时保持 `POSITIONS` 中的顺序。位置读不出时返回空列表，阵容规则会把该球员当作
没有可用位置处理。

### 球队与合同

```rust
let team = Some(u64_at(p.team)).filter(|&team| is_user_pointer(team));
let contract = Some(u64_at(p.contract)).filter(|&contract| is_user_pointer(contract));
```

两个指针都先检查再使用。`team` 用于判断球员当前在哪支球队；`contract` 用于读：

- `contract + c.team`：合同所属球队，也就是雇主；
- `contract + c.listing`：挂牌字节。

挂牌位：

```rust
transfer_listed = listing & 1 != 0;
loan_listed     = listing & 2 != 0;
```

没有合同时，两个挂牌标记都是 `false`，`employer_team` 为 `None`。这比整名球员
读取失败更合理：没有合同的球员仍然可以参与增长。

## 为什么读不出就返回 `None`

`read_player` 的调用方是 `team_players` 和 `agreed_moves`。名单里可能混有编辑器还
不理解的子类、临时对象或已经失效的指针。单个对象读失败不应该让整份名单失败；
调用方用 `filter_map` 跳过 `None`，保留其余球员。

真正的入口错误（列表头读不出、俱乐部不匹配）由 `squad.rs` 返回，而不是在这里
伪装成“没有球员”。

## 相关文件

- [squad.md](squad.md)：从球队名单批量读取球员
- [transfer.md](transfer.md)：从报价读取球员对象
- [lib.md](lib.md)：`GameRead` 接口
