# `player.rs` — 单个球员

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

不同对象版本的字段位置不同。`person_shift` 会遍历 `p.person_block_shifts`，用姓名片段打分：

```text
完整姓名、名、姓各能读出且像名字 → 加分
UID 为 0 → 直接 0 分
```

取得分最高的偏移。结果按对象类名缓存在调用方的 `HashMap` 里。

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

## 例子

在 crate 内部，从对象地址读取一名球员：

```rust
use std::collections::HashMap;

let mut shifts = HashMap::new();
let player = player::read_player(
    &session.process,
    &session.layout.player,
    &session.layout.contract,
    object,
    &mut shifts,
)
.ok_or("the object is not a player")?;

println!(
    "{}  CA {}  PA {}  positions {:?}",
    player.name, player.current_ability, player.potential_ability, player.positions
);
```

判断一名球员是否已被挂牌或列入租借名单：

```rust
if player.transfer_listed {
    println!("{} is on the transfer list", player.name);
}
if player.loan_listed {
    println!("{} is on the loan list", player.name);
}
```

判断他是否被租借到其他俱乐部：

```rust
if let (Some(team), Some(employer)) = (player.team, player.employer_team)
    && team != employer
{
    println!("{} is on loan from {employer:#x}", player.name);
}
```

## 相关文件

- `squad.md`：球队名单一次读取多名球员
- `pointer.md`：列表读取
