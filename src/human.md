# `human.rs`

读取“人类经理（主控）执教的俱乐部”。只沿游戏自己的指针走，不扫描俱乐部总表。

## `Club`

```rust
pub struct Club {
    pub uid: u32,
    pub address: u64,
}
```

- `uid`：俱乐部在游戏里的 UID，下一支工具用它做身份校验。
- `address`：俱乐部对象地址，只在当前进程内有效。读球队列表时直接用它，省掉按 UID 反查俱乐部的一步。

## `human_clubs`

```rust
pub fn human_clubs(session: &Session) -> Result<Vec<Club>, String>
```

返回 `Vec` 是因为一局游戏可能有多个主控经理；每个主控对应一个俱乐部。单个经理时通常只有一项。

流程：

```text
session.layout.familiarity
  → session.manager_place(Manager::Training)
  → plugin.base + place.rva
  → 训练经理对象
  → 训练经理 + familiarity.managers 的 begin/end
  → 每个 keeper
  → keeper + familiarity.club
  → 俱乐部对象
  → 俱乐部对象 + layout.club.uid
```

### 训练经理

`FamiliarityLayout` 是上游为“训练经理”维护的 layout，里面有：

- `managers`：训练经理对象里 keeper 列表的位置；
- `club`：每个 keeper 对象里俱乐部指针的位置。

`manager_place(Manager::Training)` 给出训练经理静态指针的 RVA。它是上游按 build profile 定位的，不是我们硬编码的地址。

训练经理本来就是游戏为人类经理保存记录的地方，所以从它出发比“遍历俱乐部再猜哪个是主控”更直接，也更快。

### 校验

```rust
let manager = read(session.plugin.base + place.rva)?;
let begin = read(manager + familiarity.managers)?;
let end = read(manager + familiarity.managers + 8)?;
if end < begin
    || !(end - begin).is_multiple_of(8)
    || end - begin > 8 * MOST_MANAGERS
{ ... }
```

keeper 列表是 `(begin, end)` 两个地址。这里检查：

- `end` 不小于 `begin`；
- 长度是 8 的倍数（每项一个指针）；
- 不超过 `MOST_MANAGERS`。

最后一条是防御性上限。列表被读错时，不加限制就可能把大段内存当成指针数组。`64` 远超一局游戏的实际主控数。

### 单个 keeper 失败也整体失败

```rust
let keeper = read(at)?;
let address = read(keeper + familiarity.club)?;
```

列表通过整体校验后，正常的主控记录应该指向可读的 keeper 和俱乐部。读取 keeper 或俱乐部指针失败时直接返回 `Err`，而不是跳过：跳过会让结果少一个俱乐部却仍然返回成功，调用方无法区分“只有一个主控”和“另一个主控读失败”。严格报错至少能暴露数据与预期不一致。

### 俱乐部类名

```rust
let Some(class) = class_of(process, &session.plugin, address) else {
    return Err(...);
};
if class != mangled("db::CLUB") { return Err(...); }
```

`class_of` 从对象开头的 vtable 读出 RTTI 类名，确认 keeper 指向的确实是俱乐部，而不是任意可读对象。当前 build 的人类俱乐部类名是 `db::CLUB`；这个名称和 layout 一样绑定 build，版本变化时要一起核对。

### UID 与去重

```rust
let uid = process.read_u32(address + session.layout.club.uid)?;
if !clubs.iter().any(|club| club.uid == uid) { ... }
```

UID 用于标识和去重。同一个俱乐部可能被多个 keeper 指向，按 UID 去重。

### 空结果的语义

```rust
if clubs.is_empty() {
    return Err("the training manager keeps no human club (is a save loaded?)".to_owned());
}
```

空列表常见于游戏停在主菜单、还没读档。把它当成错误而不是“0 个主控俱乐部”，调用方能直接看到原因。

## 必要性

上游公开了 `Session::manager_place`、`FamiliarityLayout` 和 `Process::read_u64`，但没有一个公开函数直接返回“人类经理的俱乐部”。剩下的这段就是把这些零件连起来：

```text
静态指针 → 训练经理 → keeper 列表 → keeper 的俱乐部 → UID
```

`MOST_MANAGERS` 上限、俱乐部类名校验和 UID 去重是这个项目自己的约束，不是上游 API 的一部分。

如果上游以后公开等价的定向读取，这个文件可以删掉直接调用；在当前版本里，它是必需的一小段连接逻辑。
