# `lib.rs` — 读取层入口

## 职责

`fm27-game-read` 的唯一入口文件，负责：

- 连接正在运行的 FM27；
- 定义 `GameRead` 接口；
- 把接口实现委托给 `fmlibre-core` 的 `growth` 模块；
- 对外重新导出数据类型。

窗口和测试只依赖这里，不需要知道读取逻辑在 core 里怎么组织。

## 公开接口

```rust
pub fn connect() -> Result<Session, String>;
pub fn date_text(date: FmDate) -> String;

pub trait GameRead {
    fn club_at(&self, address: u64) -> Option<ClubIdentity>;
    fn human_clubs(&self) -> Result<Vec<ClubIdentity>, String>;
    fn team_objects_at(&self, club: u64, uid: u32) -> Result<Vec<u64>, String>;
    fn linked_team_addresses(&self, club: u64) -> Vec<u64>;
    fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String>;
    fn agreed_moves(&self) -> Result<Vec<AgreedMove>, String>;
}

pub use fmlibre_core::growth::{AgreedMove, ClubIdentity, TeamPlayer};
```

## 连接

```rust
connect()
  → find_game()
  → Process::open_read_write()
  → Session::connect(process, ArraySource::ProfileFirst)
```

`Session` 会读取构建的 layout 与 profile，之后所有读取都通过它完成。

## 委托关系

`impl GameRead for Session` 每个方法只有一行，调用 core 的 `growth` 模块：

```rust
fn team_players(&self, team: u64) -> Result<Vec<TeamPlayer>, String> {
    growth::team_players(self, team)
}
```

`growth` 直接在 `Session` 上读取，因此这里不需要再拼装 `Process` 或 layout。

## 平台限制

文件开头有：

```rust
#![cfg(any(windows, target_os = "macos"))]
```

整个 crate 只在 Windows 和 macOS 上编译。

## 内存示例

一次完整读取在内存里走过的链条（地址和值都是示例，实际取决于本次进程）：

```text
game_plugin.dll 基址              0x0000_07FF_2A00_0000
  + training_manager RVA          0x0000_0000_0012_3456
  └─ 训练经理                    0x0000_01F2_1A2B_0000
       +0x40 managers begin       0x0000_01F2_1A2B_1000
       +0x48 managers end         0x0000_01F2_1A2B_1010   → 2 名人类经理
         [0x…1000] → 经理         0x0000_01F2_1A2B_2000
             +0x78 club → 俱乐部   0x0000_01F2_1A2B_3000
                 +0x0C uid        0x0000_02D8            (728, Tottenham Hotspur)
                 +0xC0 name →     "Tottenham Hotspur"
                 +0x18 teams begin     0x0000_01F2_1A2B_4100
                 +0x20 teams end       0x0000_01F2_1A2B_4108
                 +0x28 teams capacity  0x0000_01F2_1A2B_4110
                       [0x…4100] → 球队 0x0000_01F2_1A2B_5000
                           +0x30 club = 0x0000_01F2_1A2B_3000  ← 必须指回
                           +0x38 players begin     0x0000_01F2_1A2B_6100
                           +0x40 players end       0x0000_01F2_1A2B_61C8  → 25 名球员
                           +0x48 players capacity  0x0000_01F2_1A2B_61C8
                                 [0x…6100] → 球员 0x0000_01F2_1A2B_7000
```

每一步都只读指针指向的对象，不扫描俱乐部数组或球员总表。

## 相关文件

- [game-read-club.md](../../../docs/game-read-club.md)：俱乐部与球队
- [game-read-squad.md](../../../docs/game-read-squad.md)：球队名单
- [game-read-transfer.md](../../../docs/game-read-transfer.md)：已同意转会
- [game-read-player.md](../../../docs/game-read-player.md)：单个球员
- [pointer-lists.md](../../../docs/pointer-lists.md)：指针列表（来自 `fmlibre-core`）
