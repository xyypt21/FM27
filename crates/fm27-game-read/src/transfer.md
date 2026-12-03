# `transfer.rs` — 已同意的转会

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

## 例子

列出所有已同意、尚未执行的转会：

```rust
use fmlibre_core::Session;
use fm27_game_read::GameRead;

fn print_moves(session: &Session) -> Result<(), String> {
    for moved in session.agreed_moves()? {
        let kind = if moved.loan { "loan" } else { "transfer" };
        println!(
            "{}: {:#x} -> {:#x} on {:?} ({kind})",
            moved.name, moved.seller_team, moved.buyer_team, moved.move_day
        );
    }
    Ok(())
}
```

只关心加入我方球队的转会：

```rust
let ours = [team_a, team_b];
for moved in session.agreed_moves()? {
    if ours.contains(&moved.buyer_team) {
        println!("{} joins on {:?}", moved.name, moved.move_day);
    }
}
```

## 相关文件

- `player.md`：`TeamPlayer` 的读取
- `pointer.md`：报价列表
- `lib.md`：`GameRead::agreed_moves`
