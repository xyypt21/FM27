# 单个球员（`players.rs`）

文件：`rust/crates/fm27-game-read/src/players.rs`

## 为什么需要这个文件

球队名单里放的是球员对象指针。这个文件负责把其中一个指针解析成规则层能直接使用的
`TeamPlayer`，并且同时给出写回定位信息：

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

不用游戏球员总表，是因为总表需要扫描，而且 Python 规则并不需要“全局球员”这个
概念；窗口只关心自己俱乐部和关联球队里的名单。

| 字段 | 必要性 |
| --- | --- |
| `uid` | 身份、去重、写入时校验 |
| `name` | 显示；中文名可用时用中文，否则保留英文 |
| `date_of_birth` | 计算年龄和增长目标 |
| `current_ability` / `potential_ability` | 增长与阵容规则 |
| `transfer_listed` / `loan_listed` | 出售与租借判断 |
| `positions` | 阵容深度和位置判断 |
| `team` | 判断当前在哪支球队，识别租借 |
| `employer_team` | 合同所属球队，识别租借在外的雇主 |
| `address` | 写回 CA 时直接定位对象 |
| `shift` | 写回时继续使用同一人员区块偏移 |

`address` 和 `shift` 不是展示字段，而是“读完还能写回”的定位信息。增长窗口预览后
要改 CA；如果写回时重新从名单找对象、重新探测偏移，就会多一次读取，也可能在两次
读取之间遇到存档变化。把定位信息一起返回，写回可以直接落到同一块内存。

## `read_player`

```rust
pub(crate) fn read_player(
    session: &Session,
    object: u64,
    shifts: &mut HashMap<u64, u64>,
) -> Option<TeamPlayer>
```

步骤：

```text
object
  → 检查用户指针
  → 读对象类名（vtable 指针）
  → 按类名取 shift；第一次遇到该类名时探测
  → UID 必须非 0
  → 生日、CA、PA（任一读不出就放弃）
  → 姓名、位置、当前球队
  → 合同：雇主球队、挂牌字节
  → 组装 TeamPlayer
```

## 为什么需要 `shift`

`PlayerLayout` 里有一组候选偏移 `person_block_shifts`。普通球员通常从 `0` 开始，
球员兼教练之类的对象前面可能多一块，字段整体后移。所有字段都用：

```rust
object + p.at(offset, shift)
```

读取，`shift` 选错时 UID、生日、合同会互相矛盾。固定写死 `0` 会漏掉一部分对象；
每个球员独立探测又浪费。按对象类名缓存是最省事的折中：

```rust
let class = process.read_u64(object).ok()?;
let shift = *shifts.entry(class).or_insert_with(|| person_shift(process, p, c, object));
```

同一类名只探测一次。`team_players` 和 `agreed_moves` 各自传入 `HashMap`，缓存范围
由调用方决定，不会跨存档无限增长。

## `person_shift`：按合同反查身份区块

```rust
fn person_shift(process, p, c, object) -> u64
```

遍历 `p.person_block_shifts`，返回第一个满足下面等式的候选；都不满足时回退到 0。

```text
contract + c.owner == object + p.identity() + shift
```

`contract` 从 `object + p.contract + shift` 读出。合同里的 `owner` 指回球员身份区块，
而身份区块位于对象起始处偏移 `p.identity()`、再随人员区块移动 `shift`。偏移读对时
两个独立字段自然吻合；读错时几乎不可能碰巧成立。

### 为什么还要遍历候选

合同指针自己也随人员区块移动。不先假定一个 `shift`，就读不到合同指针，所以只能
逐个候选尝试。但判据只有“合同是否指回身份区块”这一条，不需要再给生日或姓名打分。

### 为什么不给生日和姓名打分

生日和姓名是弱判据：没有名字的球员仍然正常，生日读错也可能落在合理范围内。给多个
弱判据分配权重，会让规则更难解释，也更容易误判。合同反查已经足够确定，失败时回退
到 0，普通球员因此仍能读取。

## 字段读取的取舍

### UID

```rust
let uid = process.read_u32(at(p.uid)).ok().filter(|&uid| uid != 0)?;
```

UID 是身份核心。读不出或为 0 时整个球员放弃，调用方会跳过这个对象。没有 UID 的
球员既不能去重，也不能安全写回。

### 生日、CA、PA

```rust
date_of_birth: FmDate::from_raw(u16_at(p.date_of_birth)?, u16_at(p.date_of_birth + 2)?),
current_ability: u16_at(p.current_ability)?,
potential_ability: u16_at(p.potential_ability)? as i16,
```

这三项是增长规则必需。任何一个读不出就返回 `None`，而不是返回字段缺失的球员让
上层猜。缺了它们，年龄、增长目标和 CA 写入都无从谈起。

### 姓名

```text
先用语言库查中文名（详见 names.md）
查不到时：常用名 → 名 + 姓 → 全名 → UID xxxx
```

中文名只影响显示，不改变 `uid`、`address` 等定位字段。姓名读取失败不会丢弃球员，
只影响显示；这也是为什么姓名相关读取都返回 `Option` 而不是 `?`。

### 位置

```rust
let positions = process.read_bytes(at(p.positions), POSITIONS.len()).ok()
    .map(natural_positions)
    .unwrap_or_default();
```

`natural_positions` 只保留评分不低于 `PLAYABLE_RATING` 的位置，按评分从高到低；
同分时保持 `POSITIONS` 中的顺序。位置读不出时返回空列表，阵容规则会把该球员当作
没有可用位置处理，而不是让整份名单失败。

### 球队与合同

```rust
let team = Some(u64_at(p.team)).filter(|&team| is_user_pointer(team));
let contract = Some(u64_at(p.contract)).filter(|&contract| is_user_pointer(contract));
```

两个指针都先检查再使用。`team` 用于判断当前在哪支球队；`contract` 用于读：

- `contract + c.team`：合同所属球队，也就是雇主；
- `contract + c.listing`：挂牌字节。

```rust
transfer_listed = listing & 1 != 0;
loan_listed     = listing & 2 != 0;
```

没有合同时两个挂牌标记都是 `false`，`employer_team` 为 `None`。这比整名球员读取
失败更合理：没有合同的球员仍然可以参与增长，只是不参与出售判断。

## 为什么读不出就返回 `None`

调用方是 `team_players` 和 `agreed_moves`。名单里可能混有编辑器还不理解的子类、
临时对象或失效指针。单个对象失败不应该让整份名单失败；调用方用 `filter_map` 跳过
`None`，保留其余球员。

真正的入口错误（列表头读不出、俱乐部不匹配）由 `squad.rs` 返回，而不是在这里伪装
成“没有球员”。这样调用方还能区分“名单为空”和“名单读取失败”。

## 相关文件

- [squad.md](squad.md)：从球队名单批量读取球员
- [names.md](names.md)：从游戏语言库查中文名
- [transfer.md](transfer.md)：从报价读取球员对象
- [lib.md](lib.md)：`GameRead` 接口
