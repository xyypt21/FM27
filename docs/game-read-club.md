# 定向读取：俱乐部与球队

实现在 `fmlibre-core` 的 `growth` 模块（`growth::club_at`、`human_clubs`、`team_objects_at`、`linked_team_addresses`）。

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

## 内存示例

一个俱乐部对象（地址为示例）：

```text
俱乐部 0x0000_01F2_1A2B_3000
  +0x0C  u32  uid                  0x0000_02D8            (728)
  +0xC0  u64  name                 0x0000_01F2_1A2B_5100 → "Tottenham Hotspur"
  +0x18  u64  teams begin          0x0000_01F2_1A2B_4100
  +0x20  u64  teams end            0x0000_01F2_1A2B_4108
  +0x28  u64  teams capacity       0x0000_01F2_1A2B_4110
  +0x30  u64  linked_teams begin   0x0000_0000_0000_0000 (无)
  +0x38  u64  linked_teams end     0x0000_0000_0000_0000
  +0x40  u64  linked_teams capacity 0x0000_0000_0000_0000
  +0xB9  u8   women                0x00                  (男足俱乐部)
```

`teams` 的三个指针直接位于俱乐部对象内；`0x…4100` 起才是球队指针数组：

```text
[0x0000_01F2_1A2B_4100] → 0x0000_01F2_1A2B_5000  球队
   +0x30  club = 0x0000_01F2_1A2B_3000   ← 必须等于俱乐部地址
```

若 `teams` 的 `begin == end`，说明俱乐部没有球队，结果为 `Ok(vec![])`。

关联球队的检查更严格：`linked_teams` 里的每个球队，其 `+0x30 club` 必须是另一个有效俱乐部，而且那家俱乐部的 `teams` 列表也要收录这支球队。

## 相关文件

- [lib.md](../crates/fm27-game-read/src/lib.md)：入口与接口
- `game-read-squad.md`：拿到球队地址后读取名单
