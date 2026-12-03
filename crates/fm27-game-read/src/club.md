# `club.rs` — 俱乐部与球队

## 职责

从游戏自己保存的指针读取：

- 俱乐部身份；
- 人类经理执教的俱乐部；
- 俱乐部的球队；
- 俱乐部运营的其他俱乐部的高级球队（例如 B 队）。

不经过俱乐部总表。

## 公开类型

```rust
pub struct ClubIdentity {
    pub uid: u32,
    pub name: String,
    pub address: u64,
}
```

俱乐部对象自身记录的 UID、名称和地址。

## 内部函数

| 函数 | 说明 |
| --- | --- |
| `club_at(session, address)` | 读取指定地址的俱乐部；UID 为 0、名称不像名字或指针无效时返回 `None` |
| `human_clubs(session)` | 从训练经理的经理列表读取人类经理的俱乐部，并去重 |
| `team_objects_at(session, club, uid)` | 读取俱乐部的球队；每支球队都必须指回该俱乐部 |
| `linked_team_addresses(session, club)` | 读取俱乐部的关联球队，只保留属于其他有效俱乐部的球队 |

## 读取路径

```text
human_clubs()
  训练经理静态指针
    → 经理列表 (begin, end)
    → 每个人的俱乐部指针
    → club_at()
    → 去重
    → 只保留有球队的俱乐部
```

## 数量上限

```rust
const MOST_MANAGERS: u64 = 64;
const MOST_TEAMS: u64 = 16;
```

超过上限就认为对象不是编辑器能理解的，返回错误或跳过。

## 校验原则

- 每个指针都用 `is_user_pointer` 检查；
- 俱乐部必须有非零 UID 和像名字的名称；
- 球队的 `club` 字段必须指回所属俱乐部；
- 关联球队必须属于另一个有效俱乐部，并且被对方球队列表收录。

## 例子

读取一个俱乐部的球队和关联球队：

```rust
use fmlibre_core::Session;
use fm27_game_read::{ClubIdentity, GameRead};

fn show_club(session: &Session, club: &ClubIdentity) -> Result<(), String> {
    let teams = session.team_objects_at(club.address, club.uid)?;
    let linked = session.linked_team_addresses(club.address);

    println!("{} (UID {})", club.name, club.uid);
    println!("  teams:  {}", teams.len());
    println!("  linked: {}", linked.len());
    Ok(())
}
```

直接按地址读取俱乐部，不经过总表：

```rust
if let Some(club) = session.club_at(address) {
    println!("{} (UID {})", club.name, club.uid);
}
```

读取人类经理的俱乐部：

```rust
for club in session.human_clubs()? {
    println!("{} at {:#x}", club.name, club.address);
}
```

## 相关文件

- `lib.md`：入口与接口
- `squad.md`：拿到球队地址后读取名单
