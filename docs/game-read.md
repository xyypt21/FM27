# 定向读取

成长工具需要的读取在 `fmlibre-core` 的 `growth` 模块里，与布局偏移一起维护。`fm27-game-read`
只保留连接、日期格式化和 [`GameRead`](../crates/fm27-game-read/src/lib.md) 包装。

```rust
growth::club_at(&Session, address: u64) -> Option<ClubIdentity>
growth::human_clubs(&Session) -> Result<Vec<ClubIdentity>, String>
growth::team_objects_at(&Session, club: u64, uid: u32) -> Result<Vec<u64>, String>
growth::linked_team_addresses(&Session, club: u64) -> Vec<u64>
growth::team_players(&Session, team: u64) -> Result<Vec<TeamPlayer>, String>
growth::agreed_moves(&Session) -> Result<Vec<AgreedMove>, String>
```

`ClubIdentity`、`TeamPlayer`、`AgreedMove` 定义在 `fmlibre_core::growth`，由 `fm27-game-read`
重新导出。每次读取都从游戏自己给出的指针开始，不扫描 staff、俱乐部数组或全量球员数组。

## 分篇

- [game-read-club.md](game-read-club.md)：俱乐部身份、人类经理的俱乐部、球队与关联球队
- [game-read-squad.md](game-read-squad.md)：球队名单
- [game-read-player.md](game-read-player.md)：单个球员、人员区块偏移与合同
- [game-read-transfer.md](game-read-transfer.md)：已同意、等待执行的转会与租借
- [pointer-lists.md](pointer-lists.md)：游戏使用的指针列表
